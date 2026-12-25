//! Prévias headless da geografia v8 (PPM, sem janela/GPU):
//! bacia completa vista aérea, corte transversal ao longo do rio,
//! caverna grande, montanha com neve e delta. Cores próprias
//! (procedural): nenhum arquivo do David entra na prévia.
//!
//! Uso: `cargo run --release --bin preview_geografia -- <pasta-saida>`

use std::collections::HashMap;
use std::path::PathBuf;

use jogo_voxel::biome::{biome_at, climate_at_height, Biome};
use jogo_voxel::block::{BlockId, BlockRegistry, LAVA, WATER};
use jogo_voxel::chunk::{Chunk, ChunkPos, WORLD_HEIGHT};
use jogo_voxel::generation::{generate_chunk, terrain_height, SEA_LEVEL};
use jogo_voxel::geography::{
    base_height, base_slope, river_at, rivers_near, RiverMouth, RiverPath,
};

const SEED: u64 = 20261212;

struct Img {
    w: usize,
    h: usize,
    px: Vec<[u8; 3]>,
}

impl Img {
    fn new(w: usize, h: usize, bg: [u8; 3]) -> Self {
        Self { w, h, px: vec![bg; w * h] }
    }
    fn set(&mut self, x: i32, y: i32, color: [u8; 3]) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = color;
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
    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: [u8; 3]) {
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = x0 as f32 + (x1 - x0) as f32 * t;
            let y = y0 as f32 + (y1 - y0) as f32 * t;
            self.disc(x.round() as i32, y.round() as i32, 1, color);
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

fn shade(color: [u8; 3], factor: f32) -> [u8; 3] {
    color.map(|c| (c as f32 * factor).clamp(0.0, 255.0) as u8)
}

/// Cor aérea da coluna: bioma + relevo sombreado (hillshade simples
/// pela diferença de altura para noroeste).
fn aerial_color(x: i32, z: i32) -> [u8; 3] {
    let h = terrain_height(SEED, x, z);
    if let Some(info) = river_at(SEED, x, z) {
        if info.in_channel() {
            return if info.fall { [220, 240, 255] } else { [52, 130, 205] };
        }
    }
    if h < SEA_LEVEL {
        let depth = (SEA_LEVEL - h) as f32;
        let t = (depth / 42.0).clamp(0.0, 1.0);
        return [
            (70.0 - 45.0 * t) as u8,
            (140.0 - 70.0 * t) as u8,
            (205.0 - 55.0 * t) as u8,
        ];
    }
    let climate = climate_at_height(SEED, x, z, h);
    let base = match biome_at(SEED, x, z) {
        Biome::Desert => [222, 196, 128],
        Biome::Beach => [232, 214, 160],
        Biome::SnowyTaiga => [225, 235, 240],
        Biome::Jungle => [34, 110, 52],
        Biome::Forest | Biome::DarkForest => [58, 128, 66],
        Biome::PaleGarden => [140, 150, 132],
        #[cfg(feature="qa-swamp-native")]
        Biome::Swamp => [64, 94, 62],
        Biome::Savanna => [176, 168, 92],
        Biome::Mountains => {
            if climate.temperature < 0.24 {
                [240, 246, 252]
            } else {
                [128, 124, 120]
            }
        }
        Biome::River | Biome::Lake => [52, 130, 205],
        Biome::Ocean | Biome::DeepOcean => [40, 100, 180],
        Biome::Plains => [104, 168, 82],
    };
    let slope = base_slope(SEED, x, z);
    let nw = base_height(SEED, x - 3, z - 3) - base_height(SEED, x, z);
    let factor = (1.0 + nw * 0.05 - slope * 0.18).clamp(0.55, 1.25);
    shade(base, factor)
}

/// Mapa aéreo centrado em (cx, cz) cobrindo `span` blocos.
fn aerial(cx: i32, cz: i32, span: i32, px: usize) -> Img {
    let mut img = Img::new(px, px, [30, 60, 110]);
    for py in 0..px {
        for pxx in 0..px {
            let x = cx - span / 2 + (pxx as f32 / px as f32 * span as f32) as i32;
            let z = cz - span / 2 + (py as f32 / px as f32 * span as f32) as i32;
            img.px[py * px + pxx] = aerial_color(x, z);
        }
    }
    img
}

/// Melhor bacia para a prévia: foz no mar, longa, com cachoeira e,
/// se possível, lago no caminho.
fn best_basin() -> RiverPath {
    let mut best: Option<(f32, RiverPath)> = None;
    for cz in (-3000..=3000).step_by(600) {
        for cx in (-3000..=3000).step_by(600) {
            for path in rivers_near(SEED, cx, cz) {
                if path.mouth != RiverMouth::Sea || path.points.len() < 40 {
                    continue;
                }
                let falls = path.points.iter().filter(|p| p.fall).count() as f32;
                let score = path.points.len() as f32
                    + falls * 60.0
                    + path.lakes.len() as f32 * 80.0
                    + path.points[0].level;
                if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                    best = Some((score, path));
                }
            }
        }
    }
    best.expect("bacia com foz no mar").1
}

fn block_color(registry: &BlockRegistry, id: BlockId) -> [u8; 3] {
    if id.is_air() {
        return [16, 18, 28];
    }
    if id == WATER {
        return [52, 130, 205];
    }
    if id == LAVA {
        return [240, 110, 30];
    }
    let c = registry.get(id).colors[1];
    [
        (c[0] * 255.0).clamp(0.0, 255.0) as u8,
        (c[1] * 255.0).clamp(0.0, 255.0) as u8,
        (c[2] * 255.0).clamp(0.0, 255.0) as u8,
    ]
}

fn main() {
    let out_dir = PathBuf::from(
        std::env::args().nth(1).unwrap_or_else(|| ".".to_string()),
    );
    std::fs::create_dir_all(&out_dir).expect("pasta de saída");
    let registry = BlockRegistry::new();
    let basin = best_basin();
    println!(
        "bacia escolhida: {} pontos, nascente Y exibido {:.0}, foz no mar, {} cachoeiras, {} lagos",
        basin.points.len(),
        basin.points[0].level - 64.0,
        basin.points.iter().filter(|p| p.fall).count(),
        basin.lakes.len()
    );

    // 1) Bacia completa aérea: nascente -> cachoeira -> meandro -> foz.
    let (mut min_x, mut min_z) = (f32::MAX, f32::MAX);
    let (mut max_x, mut max_z) = (f32::MIN, f32::MIN);
    for p in &basin.points {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_z = min_z.min(p.z);
        max_z = max_z.max(p.z);
    }
    let span = ((max_x - min_x).max(max_z - min_z) * 1.35) as i32;
    let (cx, cz) = (
        ((min_x + max_x) / 2.0) as i32,
        ((min_z + max_z) / 2.0) as i32,
    );
    let px = 760usize;
    let mut img = aerial(cx, cz, span, px);
    let to_px = |x: f32, z: f32| {
        (
            ((x - (cx - span / 2) as f32) / span as f32 * px as f32) as i32,
            ((z - (cz - span / 2) as f32) / span as f32 * px as f32) as i32,
        )
    };
    for pair in basin.points.windows(2) {
        let (x0, y0) = to_px(pair[0].x, pair[0].z);
        let (x1, y1) = to_px(pair[1].x, pair[1].z);
        img.line(x0, y0, x1, y1, [120, 220, 255]);
    }
    let source = basin.points[0];
    let (sx, sy) = to_px(source.x, source.z);
    img.disc(sx, sy, 6, [255, 220, 60]);
    for p in basin.points.iter().filter(|p| p.fall) {
        let (fx, fy) = to_px(p.x, p.z);
        img.disc(fx, fy, 5, [255, 255, 255]);
    }
    let mouth = basin.points[basin.points.len() - 1];
    let (mx, my) = to_px(mouth.x, mouth.z);
    img.disc(mx, my, 6, [255, 70, 60]);
    img.save(&out_dir.join("previa-geografia-bacia.ppm"));

    // 2) Corte transversal ao longo do rio: superfície -> bedrock.
    // Colunas reais geradas (cache de chunks), eixo X = distância
    // pelo curso, eixo Y = altura do mundo inteira.
    let mut chunks: HashMap<ChunkPos, Chunk> = HashMap::new();
    let mut columns: Vec<(i32, i32)> = Vec::new();
    for pair in basin.points.windows(2) {
        let steps = 4;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            columns.push((
                (pair[0].x + (pair[1].x - pair[0].x) * t) as i32,
                (pair[0].z + (pair[1].z - pair[0].z) * t) as i32,
            ));
        }
    }
    let scale_y = 2usize;
    let mut img = Img::new(columns.len(), WORLD_HEIGHT as usize * scale_y, [135, 190, 235]);
    for (col, &(x, z)) in columns.iter().enumerate() {
        let pos = ChunkPos::from_world(x, z);
        let chunk = chunks
            .entry(pos)
            .or_insert_with(|| generate_chunk(SEED, pos));
        let (lx, lz) = (x.rem_euclid(16), z.rem_euclid(16));
        for y in 0..WORLD_HEIGHT {
            let id = chunk.get(lx, y, lz);
            if id.is_air() {
                continue;
            }
            let color = block_color(&registry, id);
            for dy in 0..scale_y {
                let py = (WORLD_HEIGHT - 1 - y) as usize * scale_y + dy;
                img.px[py * img.w + col] = color;
            }
        }
    }
    img.save(&out_dir.join("previa-geografia-corte.ppm"));

    // 3) Caverna grande: chunk com mais ar subterrâneo na amostra,
    // corte no plano Z mais aberto dele.
    let mut best_cave: Option<(usize, Chunk)> = None;
    for cz in (-1200..=1200).step_by(160) {
        for cx in (-1200..=1200).step_by(160) {
            if terrain_height(SEED, cx + 8, cz + 8) < SEA_LEVEL + 6 {
                continue; // caverna em terra firme, nao sob o oceano
            }
            let chunk = generate_chunk(SEED, ChunkPos::from_world(cx, cz));
            let air = (10..SEA_LEVEL - 16)
                .flat_map(|y| (0..16).flat_map(move |z| (0..16).map(move |x| (x, y, z))))
                .filter(|&(x, y, z)| chunk.get(x, y, z).is_air())
                .count();
            if best_cave.as_ref().map(|(a, _)| air > *a).unwrap_or(true) {
                best_cave = Some((air, chunk));
            }
        }
    }
    let (cave_air, cave_chunk) = best_cave.expect("caverna na amostra");
    println!("caverna: chunk {:?} com {cave_air} celulas de ar subterraneo", cave_chunk.pos);
    let mut best_z = 8;
    let mut best_z_air = 0usize;
    for z in 0..16 {
        let air = (0..WORLD_HEIGHT)
            .flat_map(|y| (0..16).map(move |x| (x, y)))
            .filter(|&(x, y)| cave_chunk.get(x, y, z).is_air() && y < SEA_LEVEL - 8)
            .count();
        if air > best_z_air {
            best_z_air = air;
            best_z = z;
        }
    }
    let scale = 4usize;
    let mut img = Img::new(16 * scale, WORLD_HEIGHT as usize * 2, [10, 12, 20]);
    for y in 0..WORLD_HEIGHT {
        for x in 0..16 {
            let color = block_color(&registry, cave_chunk.get(x, y, best_z));
            for dy in 0..2 {
                for dx in 0..scale {
                    let py = (WORLD_HEIGHT - 1 - y) as usize * 2 + dy;
                    img.px[py * img.w + x as usize * scale + dx] = color;
                }
            }
        }
    }
    img.save(&out_dir.join("previa-geografia-caverna.ppm"));

    // 4) Montanha com neve: ponto mais alto da amostra, mapa aéreo.
    let (mut peak_x, mut peak_z, mut peak_h) = (0, 0, i32::MIN);
    for z in (-3200..=3200).step_by(24) {
        for x in (-3200..=3200).step_by(24) {
            let h = terrain_height(SEED, x, z);
            if h > peak_h {
                peak_h = h;
                peak_x = x;
                peak_z = z;
            }
        }
    }
    println!("pico: ({peak_x}, {peak_z}) Y exibido {}", peak_h - 64);
    aerial(peak_x, peak_z, 640, 720)
        .save(&out_dir.join("previa-geografia-montanha.ppm"));

    // 5) Delta: foz com distributários, zoom aéreo.
    let mut delta_at: Option<(i32, i32)> = None;
    'search: for cz in (-3000..=3000).step_by(200) {
        for cx in (-3000..=3000).step_by(200) {
            for dz in (0..200).step_by(10) {
                for dx in (0..200).step_by(10) {
                    if let Some(info) = river_at(SEED, cx + dx, cz + dz) {
                        if info.delta {
                            delta_at = Some((cx + dx, cz + dz));
                            break 'search;
                        }
                    }
                }
            }
        }
    }
    let (dx, dz) = delta_at.unwrap_or((mouth.x as i32, mouth.z as i32));
    println!("delta em ({dx}, {dz})");
    aerial(dx, dz, 360, 720).save(&out_dir.join("previa-geografia-delta.ppm"));
}
