//! Pacote de texturas externo local (decisão do David, 2026-12-12).
//!
//! Regra dura: nenhum asset de terceiros é embutido nem distribuído
//! com o jogo. Este módulo só lê, em tempo de execução, um arquivo
//! que o próprio David colocou ao lado do executável (a cópia do
//! `.jar` da instalação dele, renomeada para `texturas-minecraft.jar`,
//! um `.zip` de resource pack, o `textures.zip` extraído da pasta de
//! texturas dele, ou uma pasta equivalente). Sem esse
//! arquivo, tudo continua com as texturas procedurais próprias de
//! `texture.rs`/`hud.rs` — o jogo funciona igual.
//!
//! Os layouts aceitos são `assets/minecraft/textures/…`,
//! `minecraft/textures/…` e `textures/…`, na raiz ou com uma pasta
//! extra por cima, tanto em ZIP/JAR quanto em pasta. O que é
//! aproveitado do pacote:
//! - `block/…`, `item/…` e alguns `entity/…` (recorte do rosto) viram
//!   tiles do atlas 64×64 (ver `TILE_SPECS`), substituindo também as
//!   camadas de variante do tile;
//! - `item/…`/`block/…` viram ícones de slot do HUD (ver
//!   `ITEM_ICON_SPECS`, chaveado pelo nome PT do item);
//! - `gui/sprites/hud/…` (corações, fome, ar, barra de XP) viram os
//!   ícones de status do HUD, com fallback para o atlas antigo
//!   `gui/icons.png`.
//! O que faltar no pacote (máquinas tech/cinética/armazenamento e
//! qualquer nome não mapeado) mantém o desenho procedural.
//!
//! Texturas que no vanilla são cinzas e tingidas pelo jogo (topo da
//! grama, folhas, água, fio de redstone, líquido de poção…) recebem
//! aqui um tingimento fixo equivalente, senão ficariam cinzentas.
//! Texturas animadas (tira vertical, ex. água/lava 16×512) usam o
//! primeiro quadro. Alpha é respeitado (folhas/plantas/vidro).
//!
//! Sem dependências novas: o leitor ZIP (stored + deflate), o
//! inflate (RFC 1951) e o decodificador PNG (tipos de cor 0/2/3/4/6,
//! profundidades 1/2/4/8/16, filtros e entrelaçamento Adam7) são
//! código próprio, para compilar igual no cross Windows/mingw e não
//! depender de baixar crate nova.

#[path = "texpack_banner.rs"]
pub mod banner;
#[path = "texpack_inventory_models.rs"]
mod inventory_models;
#[path = "texpack_portrait.rs"]
pub(crate) mod portrait;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::texture as tex;

/// Imagem RGBA decodificada (linha de cima primeiro, como no PNG).
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y.min(self.height - 1) * self.width + x.min(self.width - 1)) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }

    /// Primeiro quadro de uma textura animada em tira vertical
    /// (16×512 → 16×16). Imagem comum volta como está.
    pub fn first_frame(&self) -> Image {
        if self.height > self.width && self.width > 0 && self.height % self.width == 0 {
            let bytes = (self.width * self.width * 4) as usize;
            Image { width: self.width, height: self.width, rgba: self.rgba[..bytes].to_vec() }
        } else {
            self.clone()
        }
    }

    /// Recorte por frações (0..1) — usado nos rostos de entidades,
    /// cuja folha pode vir em 64×64 ou maior num resource pack.
    pub fn crop_frac(&self, frac: [f32; 4]) -> Image {
        let x0 = (frac[0] * self.width as f32).floor() as u32;
        let y0 = (frac[1] * self.height as f32).floor() as u32;
        let w = ((frac[2] * self.width as f32).round() as u32).max(1).min(self.width - x0.min(self.width - 1));
        let h = ((frac[3] * self.height as f32).round() as u32).max(1).min(self.height - y0.min(self.height - 1));
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in y0..y0 + h {
            let start = ((y * self.width + x0) * 4) as usize;
            rgba.extend_from_slice(&self.rgba[start..start + (w * 4) as usize]);
        }
        Image { width: w, height: h, rgba }
    }

    /// Multiplica o RGB por uma cor (texturas cinzas do vanilla).
    pub fn tinted(&self, tint: [u8; 3]) -> Image {
        let mut out = self.clone();
        for px in out.rgba.chunks_exact_mut(4) {
            for c in 0..3 {
                px[c] = (px[c] as u32 * tint[c] as u32 / 255) as u8;
            }
        }
        out
    }

    /// Compõe `overlay` (já no mesmo tamanho) sobre esta imagem,
    /// alpha-over padrão. É o par base+overlay do vanilla
    /// (lateral da grama, líquido da poção).
    pub fn composite(&self, overlay: &Image) -> Image {
        let mut out = self.clone();
        if overlay.width != self.width || overlay.height != self.height {
            return out;
        }
        for (dst, src) in out.rgba.chunks_exact_mut(4).zip(overlay.rgba.chunks_exact(4)) {
            let a = src[3] as u32;
            if a == 0 {
                continue;
            }
            if a == 255 {
                dst.copy_from_slice(src);
                continue;
            }
            let inv = 255 - a;
            for c in 0..3 {
                dst[c] = ((src[c] as u32 * a + dst[c] as u32 * inv) / 255) as u8;
            }
            dst[3] = (a + dst[3] as u32 * inv / 255) as u8;
        }
        out
    }

    /// Redimensiona só por vizinho mais próximo (sem média): folha
    /// de entidade reduzida por média (golem 128→64, dragão
    /// 256→64) lavava olhos/vinhas/detalhe fino — golem pálido na
    /// foto do David (2026-12-12). Pixel art pede nearest.
    pub fn scaled_nearest(&self, w: u32, h: u32) -> Image {
        if self.width == w && self.height == h {
            return self.clone();
        }
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for dy in 0..h {
            for dx in 0..w {
                let sx = (((dx as f32 + 0.5) * self.width as f32 / w as f32) as u32)
                    .min(self.width - 1);
                let sy = (((dy as f32 + 0.5) * self.height as f32 / h as f32) as u32)
                    .min(self.height - 1);
                let o = ((dy * w + dx) * 4) as usize;
                rgba[o..o + 4].copy_from_slice(&self.pixel(sx, sy));
            }
        }
        Image { width: w, height: h, rgba }
    }

    /// Redimensiona para `w`×`h`: ampliação por vizinho mais próximo
    /// (16→64 vira blocos exatos de 4×4, sem borrar) e redução por
    /// média de caixa pré-multiplicada quando o fator é inteiro
    /// (resource pack 128/256 → 64/16 sem franja escura).
    pub fn scaled(&self, w: u32, h: u32) -> Image {
        if self.width == w && self.height == h {
            return self.clone();
        }
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let box_x = if self.width > w && self.width % w == 0 { self.width / w } else { 1 };
        let box_y = if self.height > h && self.height % h == 0 { self.height / h } else { 1 };
        for dy in 0..h {
            for dx in 0..w {
                let o = ((dy * w + dx) * 4) as usize;
                if box_x > 1 || box_y > 1 {
                    // Média pré-multiplicada da caixa-fonte.
                    let (mut sr, mut sg, mut sb, mut sa, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
                    for by in 0..box_y {
                        for bx in 0..box_x {
                            let p = self.pixel(dx * box_x + bx, dy * box_y + by);
                            let a = p[3] as u64;
                            sr += p[0] as u64 * a;
                            sg += p[1] as u64 * a;
                            sb += p[2] as u64 * a;
                            sa += a;
                            n += 1;
                        }
                    }
                    if sa > 0 {
                        rgba[o] = (sr / sa) as u8;
                        rgba[o + 1] = (sg / sa) as u8;
                        rgba[o + 2] = (sb / sa) as u8;
                    }
                    rgba[o + 3] = (sa / n.max(1)) as u8;
                } else {
                    let sx = (((dx as f32 + 0.5) * self.width as f32 / w as f32) as u32)
                        .min(self.width - 1);
                    let sy = (((dy as f32 + 0.5) * self.height as f32 / h as f32) as u32)
                        .min(self.height - 1);
                    rgba[o..o + 4].copy_from_slice(&self.pixel(sx, sy));
                }
            }
        }
        Image { width: w, height: h, rgba }
    }
}

// ---- inflate (RFC 1951) + zlib (RFC 1950), código próprio ----

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit: u32,
}

impl BitReader<'_> {
    fn bits(&mut self, count: u32) -> Result<u32, String> {
        let mut value = 0u32;
        for i in 0..count {
            let byte = *self.data.get(self.pos).ok_or("deflate truncado")?;
            value |= (((byte >> self.bit) & 1) as u32) << i;
            self.bit += 1;
            if self.bit == 8 {
                self.bit = 0;
                self.pos += 1;
            }
        }
        Ok(value)
    }

    fn align_byte(&mut self) {
        if self.bit > 0 {
            self.bit = 0;
            self.pos += 1;
        }
    }
}

/// Tabela de Huffman canônica (decodificação estilo puff).
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Result<Huffman, String> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            if len > 15 {
                return Err("comprimento Huffman inválido".into());
            }
            counts[len as usize] += 1;
        }
        counts[0] = 0;
        // Código incompleto/oversubscrito é erro (exceto o caso de um
        // único símbolo, que o deflate usa para distâncias).
        let mut left = 1i32;
        for len in 1..16 {
            left <<= 1;
            left -= counts[len] as i32;
            if left < 0 {
                return Err("código Huffman oversubscrito".into());
            }
        }
        let mut offsets = [0u16; 16];
        for len in 1..15 {
            offsets[len + 1] = offsets[len] + counts[len];
        }
        let total: usize = counts[1..].iter().map(|c| *c as usize).sum();
        let mut symbols = vec![0u16; total];
        for (symbol, &len) in lengths.iter().enumerate() {
            if len > 0 {
                symbols[offsets[len as usize] as usize] = symbol as u16;
                offsets[len as usize] += 1;
            }
        }
        Ok(Huffman { counts, symbols })
    }

    fn decode(&self, reader: &mut BitReader) -> Result<u16, String> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= reader.bits(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("símbolo Huffman inválido".into())
    }
}

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
    131, 163, 195, 227, 258,
];
const LENGTH_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// Teto de segurança contra pacote malformado/bomba de descompressão.
const MAX_INFLATE_BYTES: usize = 256 * 1024 * 1024;

/// Descomprime um fluxo deflate cru (o do ZIP e o miolo do zlib).
pub fn inflate(data: &[u8]) -> Result<Vec<u8>, String> {
    inflate_capped(data, MAX_INFLATE_BYTES)
}

pub(crate) fn inflate_capped(data: &[u8], cap: usize) -> Result<Vec<u8>, String> {
    let mut reader = BitReader { data, pos: 0, bit: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = reader.bits(1)?;
        match reader.bits(2)? {
            0 => {
                // Bloco stored: alinha e copia LEN bytes.
                reader.align_byte();
                let len = u16::from_le_bytes([
                    *data.get(reader.pos).ok_or("deflate truncado")?,
                    *data.get(reader.pos + 1).ok_or("deflate truncado")?,
                ]) as usize;
                let start = reader.pos + 4; // LEN + NLEN
                let end = start.checked_add(len).ok_or("deflate truncado")?;
                out.extend_from_slice(data.get(start..end).ok_or("deflate truncado")?);
                reader.pos = end;
            }
            kind @ (1 | 2) => {
                let (lit, dist) = if kind == 1 {
                    let mut lit_lengths = [0u8; 288];
                    lit_lengths[0..144].fill(8);
                    lit_lengths[144..256].fill(9);
                    lit_lengths[256..280].fill(7);
                    lit_lengths[280..288].fill(8);
                    (Huffman::new(&lit_lengths)?, Huffman::new(&[5u8; 30])?)
                } else {
                    let hlit = reader.bits(5)? as usize + 257;
                    let hdist = reader.bits(5)? as usize + 1;
                    let hclen = reader.bits(4)? as usize + 4;
                    const ORDER: [usize; 19] = [
                        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
                    ];
                    let mut code_lengths = [0u8; 19];
                    for &index in ORDER.iter().take(hclen) {
                        code_lengths[index] = reader.bits(3)? as u8;
                    }
                    let code_huff = Huffman::new(&code_lengths)?;
                    let mut lengths = vec![0u8; hlit + hdist];
                    let mut i = 0;
                    while i < lengths.len() {
                        let symbol = code_huff.decode(&mut reader)?;
                        match symbol {
                            0..=15 => {
                                lengths[i] = symbol as u8;
                                i += 1;
                            }
                            16 => {
                                if i == 0 {
                                    return Err("repetição Huffman sem anterior".into());
                                }
                                let previous = lengths[i - 1];
                                let repeat = 3 + reader.bits(2)? as usize;
                                if i + repeat > lengths.len() {
                                    return Err("comprimentos Huffman excedem".into());
                                }
                                lengths[i..i + repeat].fill(previous);
                                i += repeat;
                            }
                            17 => {
                                let repeat = 3 + reader.bits(3)? as usize;
                                if i + repeat > lengths.len() {
                                    return Err("comprimentos Huffman excedem".into());
                                }
                                i += repeat;
                            }
                            18 => {
                                let repeat = 11 + reader.bits(7)? as usize;
                                if i + repeat > lengths.len() {
                                    return Err("comprimentos Huffman excedem".into());
                                }
                                i += repeat;
                            }
                            _ => return Err("símbolo de comprimento inválido".into()),
                        }
                    }
                    if lengths[256] == 0 {
                        return Err("deflate sem símbolo de fim de bloco".into());
                    }
                    (
                        Huffman::new(&lengths[..hlit])?,
                        Huffman::new(&lengths[hlit..])?,
                    )
                };
                loop {
                    let symbol = lit.decode(&mut reader)?;
                    match symbol {
                        0..=255 => out.push(symbol as u8),
                        256 => break,
                        257..=285 => {
                            let index = (symbol - 257) as usize;
                            let length = LENGTH_BASE[index] as usize
                                + reader.bits(LENGTH_EXTRA[index])? as usize;
                            let dist_symbol = dist.decode(&mut reader)? as usize;
                            if dist_symbol >= 30 {
                                return Err("distância deflate inválida".into());
                            }
                            let distance = DIST_BASE[dist_symbol] as usize
                                + reader.bits(DIST_EXTRA[dist_symbol])? as usize;
                            if distance > out.len() {
                                return Err("distância deflate além do início".into());
                            }
                            let start = out.len() - distance;
                            for offset in 0..length {
                                let byte = out[start + offset];
                                out.push(byte);
                            }
                        }
                        _ => return Err("símbolo literal inválido".into()),
                    }
                    if out.len() > cap {
                        return Err("descompressão grande demais".into());
                    }
                }
            }
            _ => return Err("tipo de bloco deflate reservado".into()),
        }
        if out.len() > cap {
            return Err("descompressão grande demais".into());
        }
        if last == 1 {
            return Ok(out);
        }
    }
}

/// Fluxo zlib (cabeçalho de 2 bytes + deflate + Adler-32, que não
/// conferimos: PNG/ZIP já têm CRC próprio e um Adler errado não
/// muda os pixels).
fn zlib_decompress(data: &[u8], cap: usize) -> Result<Vec<u8>, String> {
    if data.len() < 2 {
        return Err("zlib truncado".into());
    }
    if data[0] & 0x0f != 8 {
        return Err("zlib com método desconhecido".into());
    }
    inflate_capped(&data[2..], cap)
}

/// CRC-32 (IEEE) do ZIP/PNG.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}

// ---- decodificador PNG, código próprio ----

/// Decodifica um PNG para RGBA 8 bits/canal. Suporta tipos de cor
/// 0 (cinza), 2 (RGB), 3 (paleta, com tRNS), 4 (cinza+alpha) e 6
/// (RGBA), profundidades 1/2/4/8/16 (16 usa o byte alto), todos os
/// filtros e entrelaçamento Adam7. Gama/perfil de cor são ignorados
/// (as texturas do vanilla não dependem disso).
pub fn decode_png(data: &[u8]) -> Result<Image, String> {
    decode_png_capped(data, 8192, MAX_INFLATE_BYTES)
}

fn decode_png_capped(data: &[u8], max_side: u32, inflate_cap: usize) -> Result<Image, String> {
    const SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    if data.len() < 8 || data[..8] != SIGNATURE {
        return Err("não é PNG (assinatura)".into());
    }
    let (mut width, mut height, mut bit_depth, mut color_type, mut interlace) = (0u32, 0u32, 0u8, 0u8, 0u8);
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();
    let mut idat: Vec<u8> = Vec::new();
    let mut pos = 8usize;
    while pos + 8 <= data.len() {
        let len = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        let kind = &data[pos + 4..pos + 8];
        let start = pos + 8;
        let end = start.checked_add(len).filter(|e| *e + 4 <= data.len()).ok_or("chunk PNG truncado")?;
        let chunk = &data[start..end];
        match kind {
            b"IHDR" => {
                if len < 13 {
                    return Err("IHDR curto".into());
                }
                width = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                height = u32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
                bit_depth = chunk[8];
                color_type = chunk[9];
                interlace = chunk[12];
                if width == 0 || height == 0 || width > max_side || height > max_side {
                    return Err(format!("dimensões PNG absurdas: {width}x{height}"));
                }
            }
            b"PLTE" => {
                palette = chunk.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
            }
            b"tRNS" => trns = chunk.to_vec(),
            b"IDAT" => idat.extend_from_slice(chunk),
            b"IEND" => break,
            _ => {}
        }
        pos = end + 4; // pula o CRC (não conferimos: pixel errado é visível, não fatal)
    }
    if width == 0 || idat.is_empty() {
        return Err("PNG sem IHDR/IDAT".into());
    }
    let channels: u32 = match color_type {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        other => return Err(format!("tipo de cor PNG não suportado: {other}")),
    };
    if !matches!(bit_depth, 1 | 2 | 4 | 8 | 16) || (bit_depth < 8 && !matches!(color_type, 0 | 3)) {
        return Err(format!("profundidade PNG não suportada: {bit_depth}"));
    }
    let raw = zlib_decompress(&idat, inflate_cap)?;
    let mut image = Image { width, height, rgba: vec![0u8; (width * height * 4) as usize] };

    // Passadas: 1 sem entrelaçamento, 7 no Adam7 (x0, y0, dx, dy).
    let passes: &[(u32, u32, u32, u32)] = if interlace == 1 {
        &[(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]
    } else if interlace == 0 {
        &[(0, 0, 1, 1)]
    } else {
        return Err(format!("entrelaçamento PNG desconhecido: {interlace}"));
    };

    let bits_per_pixel = channels * bit_depth as u32;
    let filter_bpp = (bits_per_pixel.div_ceil(8)).max(1) as usize;
    let mut cursor = 0usize;
    for &(x0, y0, dx, dy) in passes {
        if width <= x0 || height <= y0 {
            continue;
        }
        let pass_w = (width - x0).div_ceil(dx);
        let pass_h = (height - y0).div_ceil(dy);
        let row_bytes = (pass_w * bits_per_pixel).div_ceil(8) as usize;
        let mut previous = vec![0u8; row_bytes];
        for row in 0..pass_h {
            let filter = *raw.get(cursor).ok_or("dados PNG truncados")?;
            cursor += 1;
            let line = raw.get(cursor..cursor + row_bytes).ok_or("dados PNG truncados")?;
            cursor += row_bytes;
            let mut current = line.to_vec();
            unfilter(filter, &mut current, &previous, filter_bpp)?;
            for col in 0..pass_w {
                let rgba = png_pixel(&current, col, channels, bit_depth, color_type, &palette, &trns);
                let x = x0 + col * dx;
                let y = y0 + row * dy;
                let o = ((y * width + x) * 4) as usize;
                image.rgba[o..o + 4].copy_from_slice(&rgba);
            }
            previous = current;
        }
    }
    Ok(image)
}

fn unfilter(filter: u8, current: &mut [u8], previous: &[u8], bpp: usize) -> Result<(), String> {
    match filter {
        0 => {}
        1 => {
            for i in bpp..current.len() {
                current[i] = current[i].wrapping_add(current[i - bpp]);
            }
        }
        2 => {
            for i in 0..current.len() {
                current[i] = current[i].wrapping_add(previous[i]);
            }
        }
        3 => {
            for i in 0..current.len() {
                let left = if i >= bpp { current[i - bpp] as u16 } else { 0 };
                let up = previous[i] as u16;
                current[i] = current[i].wrapping_add(((left + up) / 2) as u8);
            }
        }
        4 => {
            for i in 0..current.len() {
                let a = if i >= bpp { current[i - bpp] as i32 } else { 0 };
                let b = previous[i] as i32;
                let c = if i >= bpp { previous[i - bpp] as i32 } else { 0 };
                let p = a + b - c;
                let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                let predictor = if pa <= pb && pa <= pc {
                    a
                } else if pb <= pc {
                    b
                } else {
                    c
                };
                current[i] = current[i].wrapping_add(predictor as u8);
            }
        }
        other => return Err(format!("filtro PNG desconhecido: {other}")),
    }
    Ok(())
}

/// Amostra bruta (valor na profundidade original) do canal `channel`
/// do pixel `col` numa linha já desfiltrada.
fn png_sample(row: &[u8], col: u32, channel: u32, channels: u32, bit_depth: u8) -> u32 {
    match bit_depth {
        16 => {
            let i = ((col * channels + channel) * 2) as usize;
            ((row[i] as u32) << 8) | row[i + 1] as u32
        }
        8 => row[(col * channels + channel) as usize] as u32,
        depth => {
            // 1/2/4 bits: só cinza/paleta (1 canal), empacotado MSB primeiro.
            let bit = col * depth as u32;
            let byte = row[(bit / 8) as usize];
            let shift = 8 - depth as u32 - (bit % 8);
            ((byte >> shift) & ((1u16 << depth) - 1) as u8) as u32
        }
    }
}

fn sample_to_u8(value: u32, bit_depth: u8) -> u8 {
    match bit_depth {
        16 => (value >> 8) as u8,
        8 => value as u8,
        depth => (value * 255 / ((1u32 << depth) - 1)) as u8,
    }
}

fn png_pixel(
    row: &[u8],
    col: u32,
    channels: u32,
    bit_depth: u8,
    color_type: u8,
    palette: &[[u8; 3]],
    trns: &[u8],
) -> [u8; 4] {
    let sample = |channel: u32| png_sample(row, col, channel, channels, bit_depth);
    match color_type {
        0 => {
            let gray = sample(0);
            let alpha = if trns.len() >= 2
                && gray == ((trns[0] as u32) << 8 | trns[1] as u32)
            {
                0
            } else {
                255
            };
            let v = sample_to_u8(gray, bit_depth);
            [v, v, v, alpha]
        }
        2 => {
            let (r, g, b) = (sample(0), sample(1), sample(2));
            let alpha = if trns.len() >= 6
                && r == ((trns[0] as u32) << 8 | trns[1] as u32)
                && g == ((trns[2] as u32) << 8 | trns[3] as u32)
                && b == ((trns[4] as u32) << 8 | trns[5] as u32)
            {
                0
            } else {
                255
            };
            [
                sample_to_u8(r, bit_depth),
                sample_to_u8(g, bit_depth),
                sample_to_u8(b, bit_depth),
                alpha,
            ]
        }
        3 => {
            let index = sample(0) as usize;
            let rgb = palette.get(index).copied().unwrap_or([255, 0, 255]);
            let alpha = trns.get(index).copied().unwrap_or(255);
            [rgb[0], rgb[1], rgb[2], alpha]
        }
        4 => {
            let v = sample_to_u8(sample(0), bit_depth);
            [v, v, v, sample_to_u8(sample(1), bit_depth)]
        }
        _ => [
            sample_to_u8(sample(0), bit_depth),
            sample_to_u8(sample(1), bit_depth),
            sample_to_u8(sample(2), bit_depth),
            sample_to_u8(sample(3), bit_depth),
        ],
    }
}

// ---- fonte do pacote: .jar/.zip (ZIP) ou pasta ----

#[derive(Clone)]
struct ZipEntry {
    method: u16,
    crc: u32,
    compressed: std::ops::Range<usize>,
    uncompressed_size: u64,
}

enum Source {
    Zip { bytes: Vec<u8>, entries: HashMap<String, (u8, ZipEntry)> },
    Folder(Vec<PathBuf>),
}

impl Source {
    fn open(path: &Path) -> Result<Self, String> {
        if path.is_dir() {
            Ok(Self::Folder(folder_roots(path)))
        } else {
            let bytes = std::fs::read(path).map_err(|e| format!("ler {}: {e}", path.display()))?;
            index_zip(bytes)
        }
    }

    /// Lê um caminho canônico relativo à raiz do pacote
    /// (ex. `assets/minecraft/textures/block/stone.png`). Em pasta,
    /// tenta também `minecraft/textures/…`, `textures/…` e o sufixo
    /// direto (quando a própria pasta apontada já é `textures/`),
    /// em qualquer raiz candidata — layout mais canônico primeiro.
    /// Em ZIP, os aliases equivalentes já foram indexados.
    fn read(&self, rel: &str) -> Option<Vec<u8>> {
        match self {
            Source::Folder(roots) => {
                let suffix = rel.strip_prefix("assets/minecraft/textures/").unwrap_or(rel);
                let candidates = [
                    rel.to_string(),
                    format!("minecraft/textures/{suffix}"),
                    format!("textures/{suffix}"),
                    suffix.to_string(),
                ];
                for candidate in &candidates {
                    for root in roots {
                        if let Ok(bytes) = std::fs::read(root.join(candidate)) {
                            return Some(bytes);
                        }
                    }
                }
                None
            }
            Source::Zip { bytes, entries } => {
                let (_, entry) = entries.get(rel)?;
                extract_zip_entry(bytes, entry).ok()
            }
        }
    }

    // Para imagens pontuais de tamanho conhecido, não descompactar
    // entradas grandes do pacote inteiro só para rejeitá-las depois.
    fn read_exact_capped(&self, rel: &str, cap: usize) -> Option<Vec<u8>> {
        match self {
            Source::Folder(roots) => {
                use std::io::Read;
                for root in roots {
                    let Ok(file) = std::fs::File::open(root.join(rel)) else { continue; };
                    let mut bytes = Vec::new();
                    if file.take(cap as u64 + 1).read_to_end(&mut bytes).is_ok() && bytes.len() <= cap {
                        return Some(bytes);
                    }
                }
                None
            }
            Source::Zip { bytes, entries } => {
                let (_, entry) = entries.get(rel)?;
                let size = usize::try_from(entry.uncompressed_size).ok()?;
                if size > cap { return None; }
                let raw = bytes.get(entry.compressed.clone())?;
                let out = match entry.method {
                    0 if raw.len() == size => raw.to_vec(),
                    8 => inflate_capped(raw, size).ok()?,
                    _ => return None,
                };
                (out.len() == size && crc32(&out) == entry.crc).then_some(out)
            }
        }
    }

    fn read_image(&self, rel: &str) -> Result<Image, String> {
        let bytes = self.read(rel).ok_or_else(|| format!("ausente: {rel}"))?;
        decode_png(&bytes).map_err(|e| format!("{rel}: {e}"))
    }
}

#[cfg(feature="qa-bat-native")]
pub(crate) fn load_local_bat_sheet(path:&Path)->Result<Image,String>{
    let s=Source::open(path)?;
    let raw=s.read_exact_capped("assets/minecraft/textures/entity/bat.png",256*1024)
        .ok_or("folha local de morcego ausente")?;
    let img=decode_png_capped(&raw,128,64*1024)?;
    if img.width!=img.height||!matches!(img.width,32|64){return Err("folha morcego incompatível".into());}
    let img=img.scaled_nearest(64,64);
    if img.rgba.chunks_exact(4).filter(|p|p[3]>=128).count()<128{return Err("folha morcego vazia".into());}
    Ok(img)
}
#[cfg(feature="qa-endermite-native")]
pub(crate) fn load_local_endermite_sheet(path:&Path)->Result<Image,String>{
    let s=Source::open(path)?;
    let raw=s.read_exact_capped("assets/minecraft/textures/entity/endermite.png",256*1024)
        .ok_or("folha local de endermite ausente")?;
    let img=decode_png_capped(&raw,128,64*1024)?;
    if !matches!((img.width,img.height),(64,32)|(128,64)){return Err("folha endermite incompatível".into());}
    let img=img.scaled_nearest(64,64);
    if img.rgba.chunks_exact(4).filter(|p|p[3]>=128).count()<128{return Err("folha endermite vazia".into());}
    Ok(img)
}
/// Folha pontual do encontro do phantom, carregada só no QA opt-in.
pub(crate) fn load_local_phantom_sheet(path: &Path) -> Result<Image, String> {
    let source=Source::open(path)?;
    let bytes=source.read_exact_capped("assets/minecraft/textures/entity/phantom.png",512*1024)
        .ok_or("folha do phantom ausente no pacote local")?;
    let image=decode_png_capped(&bytes,128,160*1024)?;
    if image.width!=image.height || !matches!(image.width,64|128) {
        return Err("layout do phantom incompatível com a folha 64²".into());
    }
    let image=image.scaled_nearest(64,64);
    // Recuse folhas vazias nessas três regiões para não permitir
    // encontro invisível; os UVs e a aparência final seguem em QA.
    for (x0,x1,y0,y1) in [(2,8,2,4),(9,22,11,20),(31,44,13,20)] {
        if !(y0..y1).any(|y|(x0..x1).any(|x|image.pixel(x,y)[3]>=128)) {
            return Err("folha do phantom sem pixels opacos no modelo de QA".into());
        }
    }
    Ok(image)
}

/// Ensaio opt-in: só lê a folha do gato da instalação/pasta indicada.
pub(crate) fn load_local_cat_sheet(path: &Path) -> Result<Image, String> {
    let stat = std::fs::metadata(path).map_err(|e| format!("pacote tabby: {e}"))?;
    if !(stat.is_dir() || stat.is_file() && stat.len() <= 128 * 1024 * 1024) {
        return Err("pacote tabby não é uma pasta ou arquivo de até 128 MiB".into());
    }
    let source = Source::open(path)?;
    let bytes = source.read_exact_capped("assets/minecraft/textures/entity/cat/tabby.png", 256 * 1024)
        .ok_or("folha tabby ausente no pacote local")?;
    let image = decode_png_capped(&bytes, 128, 64 * 1024)?;
    if !matches!((image.width, image.height), (64, 32) | (128, 64)) {
        return Err("folha tabby precisa seguir a proporção e a grade 64×32".into());
    }
    Ok(image.scaled_nearest(64, 32))
}

fn extract_zip_entry(bytes: &[u8], entry: &ZipEntry) -> Result<Vec<u8>, String> {
    if entry.uncompressed_size > 64 * 1024 * 1024 {
        return Err("entrada ZIP grande demais".into());
    }
    let compressed = bytes.get(entry.compressed.clone()).ok_or("entrada ZIP truncada")?;
    let out = match entry.method {
        0 => compressed.to_vec(),
        8 => inflate(compressed)?,
        other => return Err(format!("método ZIP não suportado: {other}")),
    };
    if crc32(&out) != entry.crc {
        return Err("CRC da entrada ZIP não confere".into());
    }
    Ok(out)
}

fn read_u16(bytes: &[u8], pos: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*bytes.get(pos)?, *bytes.get(pos + 1)?]))
}

fn read_u32(bytes: &[u8], pos: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *bytes.get(pos)?,
        *bytes.get(pos + 1)?,
        *bytes.get(pos + 2)?,
        *bytes.get(pos + 3)?,
    ]))
}

/// Acha `segment` como trecho de caminho (início ou depois de `/`),
/// para `mytextures/` não virar alias de `textures/`.
fn find_path_segment(path: &str, segment: &str) -> Option<usize> {
    path.match_indices(segment)
        .find(|(index, _)| *index == 0 || path.as_bytes()[index - 1] == b'/')
        .map(|(index, _)| index)
}

fn folder_has_layout(dir: &Path) -> bool {
    ["assets/minecraft/textures", "minecraft/textures", "textures"]
        .iter()
        .any(|layout| dir.join(layout).is_dir())
}

/// Raízes candidatas de uma pasta de pacote: a própria pasta, o pai
/// dela quando ela já é `assets/`/`minecraft/`/`textures/`, e
/// subpastas até 4 níveis que contenham um layout conhecido (pasta
/// extra por cima, ex. `MeuPack/textures/…`). Busca limitada e sem
/// seguir symlink, para apontar a env para uma pasta grande não
/// virar varredura infinita.
fn folder_roots(path: &Path) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let push = |roots: &mut Vec<PathBuf>, candidate: PathBuf| {
        if !roots.contains(&candidate) {
            roots.push(candidate);
        }
    };
    let base_name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
    if matches!(base_name, "assets" | "minecraft" | "textures") {
        if let Some(parent) = path.parent() {
            push(&mut roots, parent.to_path_buf());
        }
    }
    push(&mut roots, path.to_path_buf());

    let mut queue: Vec<(PathBuf, usize)> = vec![(path.to_path_buf(), 0)];
    let mut visited = 0usize;
    while let Some((dir, depth)) = queue.first().cloned() {
        queue.remove(0);
        if depth >= 4 || visited >= 4096 {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut children: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
            .map(|entry| entry.path())
            .collect();
        children.sort();
        for child in children {
            visited += 1;
            if visited > 4096 {
                break;
            }
            if folder_has_layout(&child) {
                push(&mut roots, child.clone());
            }
            let child_name = child.file_name().and_then(|name| name.to_str()).unwrap_or("");
            if matches!(child_name, "assets" | "minecraft" | "textures") {
                if let Some(parent) = child.parent() {
                    push(&mut roots, parent.to_path_buf());
                }
            }
            queue.push((child, depth + 1));
        }
    }
    roots
}

/// Indexa o diretório central do ZIP (não extrai nada ainda: o .jar
/// inteiro fica em memória e só os PNGs mapeados são descomprimidos).
fn index_zip(bytes: Vec<u8>) -> Result<Source, String> {
    // End Of Central Directory: procura a assinatura de trás p/ frente.
    let tail = bytes.len().min(65_557);
    let mut eocd = None;
    for pos in (bytes.len() - tail..=bytes.len().saturating_sub(22)).rev() {
        if read_u32(&bytes, pos) == Some(0x0605_4b50) {
            eocd = Some(pos);
            break;
        }
    }
    let eocd = eocd.ok_or("não é ZIP/JAR (sem diretório central)")?;
    let count = read_u16(&bytes, eocd + 10).ok_or("ZIP truncado")? as usize;
    let mut pos = read_u32(&bytes, eocd + 16).ok_or("ZIP truncado")? as usize;
    let mut entries: HashMap<String, (u8, ZipEntry)> = HashMap::new();
    for _ in 0..count {
        if read_u32(&bytes, pos) != Some(0x0201_4b50) {
            break;
        }
        let method = read_u16(&bytes, pos + 10).ok_or("ZIP truncado")?;
        let crc = read_u32(&bytes, pos + 16).ok_or("ZIP truncado")?;
        let mut compressed_size = read_u32(&bytes, pos + 20).ok_or("ZIP truncado")? as u64;
        let mut uncompressed_size = read_u32(&bytes, pos + 24).ok_or("ZIP truncado")? as u64;
        let name_len = read_u16(&bytes, pos + 28).ok_or("ZIP truncado")? as usize;
        let extra_len = read_u16(&bytes, pos + 30).ok_or("ZIP truncado")? as usize;
        let comment_len = read_u16(&bytes, pos + 32).ok_or("ZIP truncado")? as usize;
        let mut local_offset = read_u32(&bytes, pos + 42).ok_or("ZIP truncado")? as u64;
        let name_start = pos + 46;
        let name = String::from_utf8_lossy(
            bytes.get(name_start..name_start + name_len).ok_or("ZIP truncado")?,
        )
        .replace('\\', "/");
        // ZIP64: tamanhos/offset reais moram no extra field 0x0001.
        if compressed_size == 0xffff_ffff
            || uncompressed_size == 0xffff_ffff
            || local_offset == 0xffff_ffff
        {
            let mut extra = name_start + name_len;
            let extra_end = extra + extra_len;
            while extra + 4 <= extra_end {
                let tag = read_u16(&bytes, extra).unwrap_or(0);
                let size = read_u16(&bytes, extra + 2).unwrap_or(0) as usize;
                if tag == 0x0001 {
                    let mut field = extra + 4;
                    let mut take64 = |current: u64| -> u64 {
                        if current == 0xffff_ffff {
                            let value = bytes
                                .get(field..field + 8)
                                .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
                                .unwrap_or(0);
                            field += 8;
                            value
                        } else {
                            current
                        }
                    };
                    uncompressed_size = take64(uncompressed_size);
                    compressed_size = take64(compressed_size);
                    local_offset = take64(local_offset);
                }
                extra += 4 + size;
            }
        }
        pos = name_start + name_len + extra_len + comment_len;
        let json_font = matches!(name.as_str(),
            "assets/minecraft/font/default.json" | "assets/minecraft/font/include/default.json");
        let json_model = (name.starts_with("assets/minecraft/models/item/")
            || name.starts_with("assets/minecraft/models/block/")
            || name.starts_with("assets/minecraft/items/")
            || name.starts_with("assets/minecraft/blockstates/")) && name.ends_with(".json");
        if name.ends_with('/') || !(json_font || json_model || name.to_ascii_lowercase().ends_with(".png")) {
            continue; // a arte e os metadados da fonte são lidos localmente
        }
        // Cabeçalho local: o dado começa depois de nome+extra locais
        // (que podem diferir dos do diretório central).
        let local = local_offset as usize;
        if read_u32(&bytes, local) != Some(0x0403_4b50) {
            continue;
        }
        let local_name_len = read_u16(&bytes, local + 26).unwrap_or(0) as usize;
        let local_extra_len = read_u16(&bytes, local + 28).unwrap_or(0) as usize;
        let data_start = local + 30 + local_name_len + local_extra_len;
        let data_end = data_start + compressed_size as usize;
        if data_end > bytes.len() {
            continue;
        }
        let entry = ZipEntry {
            method,
            crc,
            compressed: data_start..data_end,
            uncompressed_size,
        };
        // Chave normalizada + alias canônico
        // `assets/minecraft/textures/…` para os layouts
        // `minecraft/textures/…` e `textures/…`, na raiz ou com
        // pasta extra por cima. Se o mesmo arquivo aparecer em mais
        // de um layout, vence o mais canônico (prioridade maior);
        // empate mantém a primeira entrada do ZIP.
        let normalized = name
            .trim_start_matches("./")
            .trim_start_matches('/')
            .to_string();
        let mut insert = |key: String, priority: u8, entry: ZipEntry| {
            match entries.get(&key) {
                Some((current, _)) if *current >= priority => {}
                _ => {
                    entries.insert(key, (priority, entry));
                }
            }
        };
        insert(normalized.clone(), 0, entry.clone());
        if let Some(index) = find_path_segment(&normalized, "assets/minecraft/textures/") {
            insert(normalized[index..].to_string(), if index == 0 { 5 } else { 4 }, entry);
        } else if let Some(index) = find_path_segment(&normalized, "minecraft/textures/") {
            insert(
                format!("assets/{}", &normalized[index..]),
                if index == 0 { 3 } else { 2 },
                entry,
            );
        } else if let Some(index) = find_path_segment(&normalized, "textures/") {
            insert(
                format!("assets/minecraft/{}", &normalized[index..]),
                if index == 0 { 1 } else { 0 },
                entry,
            );
        }
    }
    if entries.is_empty() {
        return Err("ZIP/JAR sem nenhum PNG".into());
    }
    Ok(Source::Zip { bytes, entries })
}

/// Nomes procurados, nesta ordem, ao lado do executável e na pasta
/// atual. Os nomes novos (`textures.zip`, pasta `textures`) vêm
/// depois dos que já existiam, para não mudar a prioridade de quem
/// já tinha um pacote ao lado do executável.
pub const PACK_NAMES: [&str; 7] = [
    "texturas-minecraft.jar",
    "texturas-minecraft.zip",
    // assets.zip extraído do jar (o que o David enviou): traz
    // textures/ + models/ + blockstates/ juntos, então texturas e
    // modelos de bloco vêm do mesmo arquivo.
    "assets.zip",
    "texturas-minecraft",
    "assets",
    "textures.zip",
    "textures",
];

/// Primeiro pacote encontrado nos diretórios dados (versão testável
/// da descoberta, sem depender de exe/cwd).
pub fn discover_in(dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in dirs {
        for name in PACK_NAMES {
            let candidate = dir.join(name);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

fn explicitly_off(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "" | "nenhum" | "off"))
}

fn nearby_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = crate::diag::exe_dir() {
        dirs.push(dir);
    }
    if let Ok(cwd) = std::env::current_dir() {
        if !dirs.contains(&cwd) {
            dirs.push(cwd);
        }
    }
    dirs
}

/// A modding-folder path may be the game root itself or the CurseForge
/// parent. Limit discovery to the conventional Install child; never scan
/// instances, mods, arbitrary disks or download an asset.
fn push_java_root(roots:&mut Vec<PathBuf>, root:PathBuf){
    if !root.is_absolute(){return;}
    let install=root.join("Install");
    if !roots.contains(&root){roots.push(root);}
    if install.join("versions").is_dir()&&!roots.contains(&install){roots.push(install);}
}

pub(crate) fn java_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(root) = std::env::var_os("MINECRAFT_HOME").filter(|s| !s.is_empty()) {
        push_java_root(&mut roots,PathBuf::from(root));
    }
    #[cfg(target_os = "windows")]
    if let Some(root) = std::env::var_os("APPDATA").filter(|s| !s.is_empty()) {
        push_java_root(&mut roots,PathBuf::from(root).join(".minecraft"));
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME").filter(|s| !s.is_empty()) {
        push_java_root(&mut roots,PathBuf::from(home).join("Library/Application Support/minecraft"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(home) = std::env::var_os("HOME").filter(|s| !s.is_empty()) {
        push_java_root(&mut roots,PathBuf::from(home).join(".minecraft"));
    }
    // CurseForge documents a separate Minecraft installation. USERPROFILE
    // is also accepted when supplied by a local Windows-compatible shell.
    if let Some(home)=std::env::var_os("USERPROFILE").filter(|s|!s.is_empty()){
        push_java_root(&mut roots,PathBuf::from(home).join("curseforge").join("minecraft"));
    }
    #[cfg(unix)]
    if let Some(home)=std::env::var_os("HOME").filter(|s|!s.is_empty()){
        push_java_root(&mut roots,PathBuf::from(home).join("Documents").join("curseforge").join("minecraft"));
    }
    roots
}

/// A referência explícita do launcher, quando fica no layout Java
/// versions/<versão>/<versão>.jar, também identifica a raiz dos dados
/// e objetos de áudio. Não procura fora dessa instalação.
pub(crate) fn java_root_for_pin(path:&Path)->Option<PathBuf>{
    if !path.is_absolute()||!path.is_file(){return None;}
    let version=path.parent()?;
    let versions=version.parent()?;
    if versions.file_name()?.to_str()?!="versions"||path.extension()?.to_str()?!="jar"
        ||path.file_stem()?!=version.file_name()?{return None;}
    Some(versions.parent()?.to_owned())
}

/// Reutiliza somente os pins locais já produzidos pelo launcher oficial
/// da bancada A/B. Não abre diretórios arbitrários ou pesquisa discos.
/// Arquivo alterado, caminho relativo ou digest inválido são recusados.
fn read_java_pin(path:&Path)->Option<PathBuf>{
    if !path.metadata().ok().is_some_and(|m|m.is_file()&&m.len()<=16*1024){return None;}
    let bytes=std::fs::read(path).ok()?;
    let json=crate::vanilla_data::parse_json(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)).ok()?;
    let jar=PathBuf::from(json.get("path")?.as_str()?);
    let hash=json.get("sha256")?.as_str()?;
    if !jar.is_absolute()||jar.extension().is_none_or(|e|e!="jar")
        ||hash.len()!=64||!hash.bytes().all(|b|b.is_ascii_hexdigit())
        ||!jar.metadata().ok().is_some_and(|m|m.is_file()&&m.len()<=256*1024*1024){return None;}
    let bytes=std::fs::read(&jar).ok()?;
    if !crate::updater::sha256_hex(&bytes).eq_ignore_ascii_case(hash){return None;}
    Some(jar)
}
fn discover_previous_java_pin(dirs:&[PathBuf],profile:Option<&Path>)->Option<PathBuf>{
    for dir in dirs{
        if let Some(jar)=read_java_pin(&dir.join("java-local.json")){return Some(jar);}
    }
    let mut places:Vec<PathBuf>=dirs.iter().filter_map(|dir|dir.parent().map(Path::to_owned)).collect();
    if let Some(profile)=profile.filter(|p|p.is_absolute()){places.push(profile.join("Downloads"));}
    places.sort();places.dedup();
    for place in places{
        let mut candidates:Vec<_>=std::fs::read_dir(place).into_iter().flatten().flatten()
            .filter(|e|e.file_name().to_str().is_some_and(|s|s.starts_with("techcraft-bancada-texturas-ab-java-local-02ac257")))
            .map(|e|e.path().join("Resultados/referencia-java.json")).collect();
        candidates.sort();
        for candidate in candidates.into_iter().take(64){
            if let Some(jar)=read_java_pin(&candidate){return Some(jar);}
        }
    }
    None
}
/// Referência de dados e áudio, sem interferir na escolha do atlas.
/// Override do processo vence; pin antigo validado só quando ausente.
pub(crate) fn java_data_reference()->Option<PathBuf>{
    static REFERENCE:OnceLock<Option<PathBuf>>=OnceLock::new();
    REFERENCE.get_or_init(||{
        if let Some(path)=std::env::var_os("TECHCRAFT_JAVA_REF").filter(|v|!v.is_empty()){
            return Some(PathBuf::from(path));
        }
        let profile=std::env::var_os("USERPROFILE").map(PathBuf::from);
        discover_previous_java_pin(&nearby_dirs(),profile.as_deref())
    }).clone()
}

/// Descoberta legada de pacote explícito ou ao lado do jogo.
/// A instalação Java só é considerada em `load_preferred`, onde
/// o conteúdo do JAR pode ser validado antes da escolha.
pub fn discover() -> Option<PathBuf> {
    let value = std::env::var("TEXTURAS_MINECRAFT").ok();
    if explicitly_off(value.as_deref()) {
        return None;
    }
    value.as_deref().map(PathBuf::from).filter(|path| path.exists())
        .or_else(|| discover_in(&nearby_dirs()))
}

fn java_candidates(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let mut others = Vec::new();
    // Mesmo critério da bancada B: referência se presente; senão
    // os JARs de versões instaladas, por data de modificação.
    for root in roots {
        let versions = root.join("versions");
        let reference = versions.join("1.21.1/1.21.1.jar");
        if reference.is_file() && !candidates.contains(&reference) {
            candidates.push(reference.clone());
        }
        for entry in std::fs::read_dir(versions).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let path = entry.path().join(format!("{name}.jar"));
            if path != reference {
                if let Ok(metadata) = path.metadata() {
                    if metadata.is_file() {
                        others.push((metadata.modified().ok(), path));
                    }
                }
            }
        }
    }
    others.sort_unstable_by(|a, b| b.cmp(a));
    for (_, path) in others {
        if !candidates.contains(&path) {
            candidates.push(path);
        }
    }
    candidates
}

/// Sem opção explícita, usa a instalação Java local se houver os
/// materiais da bancada B. Tudo ocorre no carregamento do atlas.
pub fn load_preferred(
    setting: Option<&str>,
    dirs: &[PathBuf],
    java_ref: Option<&Path>,
    roots: &[PathBuf],
) -> Result<Option<TexturePack>, String> {
    if explicitly_off(setting) {
        return Ok(None);
    }
    if let Some(path) = setting.map(PathBuf::from).filter(|path| path.exists()) {
        return load_from_path(&path).map(Some);
    }
    let load_java = |path: &Path| -> Option<TexturePack> {
        if !path.metadata().is_ok_and(|m| m.is_file() && m.len() <= 256 * 1024 * 1024) {
            return None;
        }
        let pack = load_from_path(path).ok()?;
        [tex::TILE_STONE, tex::TILE_DIRT, tex::TILE_GRASS_TOP, tex::TILE_GRASS_SIDE,
            tex::TILE_SAND, tex::TILE_GRAVEL, tex::TILE_LOG_SIDE, tex::TILE_LEAVES, tex::TILE_WATER]
            .into_iter().all(|tile| pack.tile(tile).is_some()).then_some(pack)
    };
    // O launcher escolheu esta instalação. Um textures.zip antigo
    // achado na mesma pasta não pode sobrepor essa escolha explícita.
    if let Some(pack) = java_ref.and_then(load_java) {
        return Ok(Some(pack));
    }
    if let Some(path) = discover_in(dirs) {
        return load_from_path(&path).map(Some);
    }
    for path in java_candidates(roots) {
        if java_ref.is_some_and(|pin| pin == path) { continue; }
        if let Some(pack) = load_java(&path) {
            return Ok(Some(pack));
        }
    }
    Ok(None)
}

// ---- mapeamento vanilla → nossos tiles/ícones ----

// Tingimentos fixos equivalentes aos do vanilla (bioma planície).
const TINT_GRASS: [u8; 3] = [0x91, 0xbd, 0x59];
const TINT_FOLIAGE: [u8; 3] = [0x77, 0xab, 0x2f];
const TINT_SPRUCE: [u8; 3] = [0x61, 0x99, 0x61];
const TINT_WATER: [u8; 3] = [0x3f, 0x76, 0xe4];
const TINT_REDSTONE: [u8; 3] = [0xff, 0x33, 0x1a];

/// Como um tile nosso é montado a partir do pacote. `paths` são
/// candidatos em ordem (nome moderno primeiro, legado depois),
/// relativos a `assets/minecraft/textures/` e sem `.png`.
/// `tint` tinge a base — ou o `overlay`, quando há um (é assim que
/// o vanilla compõe lateral da grama e líquido de poção).
/// `crop` recorta uma fração da folha (rostos de entidade).
#[derive(Clone, Copy, Debug)]
pub struct TileSpec {
    pub tile: u16,
    pub paths: &'static [&'static str],
    pub tint: Option<[u8; 3]>,
    pub overlay: Option<&'static str>,
    pub crop: Option<[f32; 4]>,
}

// Macros (não funções): o slice `&[...]` precisa nascer no local
// da chamada para ser promovido a 'static na tabela const.
macro_rules! t {
    ($tile:expr, $path:expr) => {
        TileSpec { tile: $tile, paths: &[$path], tint: None, overlay: None, crop: None }
    };
}
macro_rules! t2 {
    ($tile:expr, $a:expr, $b:expr) => {
        TileSpec { tile: $tile, paths: &[$a, $b], tint: None, overlay: None, crop: None }
    };
}
macro_rules! tt {
    ($tile:expr, $path:expr, $tint:expr) => {
        TileSpec { tile: $tile, paths: &[$path], tint: Some($tint), overlay: None, crop: None }
    };
}
macro_rules! to {
    ($tile:expr, $path:expr, $overlay:expr, $tint:expr) => {
        TileSpec { tile: $tile, paths: &[$path], tint: Some($tint), overlay: Some($overlay), crop: None }
    };
}
macro_rules! tc {
    ($tile:expr, $path:expr, $crop:expr) => {
        TileSpec { tile: $tile, paths: &[$path], tint: None, overlay: None, crop: Some($crop) }
    };
}
macro_rules! tco {
    ($tile:expr, $path:expr, $overlay:expr, $crop:expr) => {
        TileSpec { tile: $tile, paths: &[$path], tint: None, overlay: Some($overlay), crop: Some($crop) }
    };
}

/// Recorte do rosto (frente da cabeça) numa folha de entidade 64×64.
const FACE_64: [f32; 4] = [8.0 / 64.0, 8.0 / 64.0, 8.0 / 64.0, 8.0 / 64.0];
/// Idem numa folha 64×32 (porco, ovelha, blaze).
const FACE_64X32: [f32; 4] = [8.0 / 64.0, 8.0 / 32.0, 8.0 / 64.0, 8.0 / 32.0];
/// Frente do torso / da perna numa folha 64×64 (roupa do mob).
const TORSO_64: [f32; 4] = [20.0 / 64.0, 20.0 / 64.0, 8.0 / 64.0, 12.0 / 64.0];
const LEG_64: [f32; 4] = [4.0 / 64.0, 20.0 / 64.0, 4.0 / 64.0, 12.0 / 64.0];
// Recortes de mob (x, y, largura, altura em px da folha vanilla;
// frações para a folha poder vir maior num resource pack).
// Quadrúpedes 64×32 (porco/ovelha): lateral do corpo e perna.
const QUAD_BODY_SIDE: [f32; 4] = [46.0 / 64.0, 16.0 / 32.0, 8.0 / 64.0, 14.0 / 32.0];
const SHEEP_LEG_FRONT: [f32; 4] = [4.0 / 64.0, 24.0 / 32.0, 4.0 / 64.0, 8.0 / 32.0];
// Humanoides 64×64: lateral da cabeça, frente do braço.
const HEAD_SIDE_64: [f32; 4] = [0.0, 8.0 / 64.0, 8.0 / 64.0, 8.0 / 64.0];
const ARM_FRONT_64: [f32; 4] = [44.0 / 64.0, 20.0 / 64.0, 4.0 / 64.0, 12.0 / 64.0];
// Aldeão 64×64: cabeça tem 10px de altura; túnica é caixa 8×12×6
// em (16,20), perna em (0,22) e a saia/avental em (0,38) — a
// profissão só pinta chapéu e avental, o resto é overlay do tipo.
const VILLAGER_HEAD_SIDE: [f32; 4] = [0.0, 8.0 / 64.0, 8.0 / 64.0, 10.0 / 64.0];
const VILLAGER_ROBE_FRONT: [f32; 4] = [22.0 / 64.0, 26.0 / 64.0, 8.0 / 64.0, 12.0 / 64.0];
const VILLAGER_LEG_FRONT: [f32; 4] = [4.0 / 64.0, 26.0 / 64.0, 4.0 / 64.0, 12.0 / 64.0];
const VILLAGER_APRON: [f32; 4] = [4.0 / 64.0, 47.0 / 64.0, 8.0 / 64.0, 15.0 / 64.0];
// Golem 128×128: frente do torso (caixa 18×12×11 em (0,40)).
const GOLEM_TORSO_FRONT: [f32; 4] = [11.0 / 128.0, 51.0 / 128.0, 18.0 / 128.0, 12.0 / 128.0];
// Enderman/blaze/wither skeleton 64×32: frente do torso do
// enderman, lateral da cabeça do blaze e braço do wither skeleton
// (a frente do torso dele é costela com alpha — tile furado).
const ENDERMAN_TORSO_FRONT: [f32; 4] = [36.0 / 64.0, 20.0 / 32.0, 8.0 / 64.0, 12.0 / 32.0];
const HEAD_SIDE_64X32: [f32; 4] = [0.0, 8.0 / 32.0, 8.0 / 64.0, 8.0 / 32.0];
const WITHER_ARM: [f32; 4] = [40.0 / 64.0, 18.0 / 32.0, 8.0 / 64.0, 12.0 / 32.0];
// Aranha 64×32: topo do abdômen e frente da cabeça (caixa em
// (32,4)); os olhos vermelhos moram na folha spider_eyes.
const SPIDER_BODY_TOP: [f32; 4] = [12.0 / 64.0, 12.0 / 32.0, 10.0 / 64.0, 12.0 / 32.0];
const SPIDER_FACE: [f32; 4] = [40.0 / 64.0, 12.0 / 32.0, 8.0 / 64.0, 8.0 / 32.0];
// Coelho 64×32: lateral do corpo e frente da cabeça (7×4 em
// (36,5), olhos escuros; o nariz rosa é caixa separada na folha).
const RABBIT_BODY_SIDE: [f32; 4] = [0.0, 18.0 / 32.0, 14.0 / 64.0, 6.0 / 32.0];
const RABBIT_FACE: [f32; 4] = [36.0 / 64.0, 5.0 / 32.0, 7.0 / 64.0, 4.0 / 32.0];
// Cabeça de ovelha/enderman tem 6px de altura na folha 64×32:
// recortar 8 deixava faixa transparente embaixo do rosto.
const FACE_64X32_H6: [f32; 4] = [8.0 / 64.0, 8.0 / 32.0, 8.0 / 64.0, 6.0 / 32.0];
// Ghast 64×32: cubo 16×16×16 — lateral e frente (rosto).
const GHAST_SIDE: [f32; 4] = [0.0, 16.0 / 32.0, 16.0 / 64.0, 16.0 / 32.0];
const GHAST_FACE: [f32; 4] = [16.0 / 64.0, 16.0 / 32.0, 16.0 / 64.0, 16.0 / 32.0];
// Mobs restantes (tiles 1090..=1098). Allay 32×32: cabeça 5×5×5
// em (0,0) — frente em (5,5); tronco 3×5×2 em (0,10), frente em
// (2,12) só nas 2 fileiras opacas (abaixo a folha afina com
// alpha); asa plana translúcida 10×5 em (0,18).
const ALLAY_TORSO_FRONT: [f32; 4] = [2.0 / 32.0, 12.0 / 32.0, 3.0 / 32.0, 2.0 / 32.0];
const ALLAY_FACE: [f32; 4] = [5.0 / 32.0, 5.0 / 32.0, 5.0 / 32.0, 5.0 / 32.0];
const ALLAY_WING: [f32; 4] = [0.0, 18.0 / 32.0, 10.0 / 32.0, 5.0 / 32.0];
// Axolote 64×64 (folha rosa `axolotl_lucy`, a padrão): cabeça
// 8×5×5 em (0,1) com os olhos virando para as laterais — o
// recorte do rosto pega 1px de cada lateral p/ o olho inteiro;
// corpo 8×4×10 em (0,11), lateral em (0,21). As outras variantes
// não têm tile próprio: o tint multiplicativo do modelo
// (`AXOLOTL_VARIANT_TINTS`) tinge esta folha rosa, como já tingia
// o tile procedural rosa.
const AXOLOTL_BODY_SIDE: [f32; 4] = [0.0, 21.0 / 64.0, 10.0 / 64.0, 4.0 / 64.0];
const AXOLOTL_FACE: [f32; 4] = [4.0 / 64.0, 6.0 / 64.0, 10.0 / 64.0, 5.0 / 64.0];
// Cabra 64×64: corpo em (1,1), lateral leste em (26,17) 16×11;
// cabeça comprida em (34,46), frente do focinho em (44,55) 5×8
// (nariz/boca escuros no topo). Os olhos moram nas laterais da
// folha e não cabem no tile frontal único — limitação assumida.
const GOAT_BODY_SIDE: [f32; 4] = [26.0 / 64.0, 17.0 / 64.0, 16.0 / 64.0, 11.0 / 64.0];
const GOAT_FACE: [f32; 4] = [44.0 / 64.0, 55.0 / 64.0, 5.0 / 64.0, 8.0 / 64.0];
// Tartaruga 128×64 (big_sea_turtle): recortes aproximados do casco,
// da pele e do rosto — sem folha no pacote, vale o procedural.
const TURTLE_SHELL_CROP: [f32; 4] = [24.0 / 128.0, 0.0, 19.0 / 128.0, 23.0 / 64.0];
const TURTLE_BODY_CROP: [f32; 4] = [0.0, 28.0 / 64.0, 19.0 / 128.0, 5.0 / 64.0];
const TURTLE_FACE_CROP: [f32; 4] = [6.0 / 128.0, 46.0 / 64.0, 6.0 / 128.0, 5.0 / 64.0];
// Golfinho 64×64 (entity/dolphin): recortes aproximados do dorso,
// da barriga, do rosto e da nadadeira — sem folha no pacote,
// vale o procedural.
const DOLPHIN_BODY_CROP: [f32; 4] = [0.0, 16.0 / 64.0, 28.0 / 64.0, 9.0 / 64.0];
const DOLPHIN_BELLY_CROP: [f32; 4] = [28.0 / 64.0, 16.0 / 64.0, 28.0 / 64.0, 9.0 / 64.0];
const DOLPHIN_FACE_CROP: [f32; 4] = [4.0 / 64.0, 4.0 / 64.0, 8.0 / 64.0, 8.0 / 64.0];
const DOLPHIN_FIN_CROP: [f32; 4] = [16.0 / 64.0, 0.0, 12.0 / 64.0, 7.0 / 64.0];
// Raposa 64×32 (entity/fox/fox e entity/fox/snow_fox): recortes
// aproximados do corpo, do rosto e da cauda — sem folha no
// pacote, vale o procedural.
const FOX_BODY_CROP: [f32; 4] = [0.0, 15.0 / 32.0, 18.0 / 64.0, 6.0 / 32.0];
const FOX_FACE_CROP: [f32; 4] = [6.0 / 64.0, 5.0 / 32.0, 6.0 / 64.0, 6.0 / 32.0];
const FOX_TAIL_CROP: [f32; 4] = [30.0 / 64.0, 15.0 / 32.0, 9.0 / 64.0, 6.0 / 32.0];
// Urso polar 128×64 (entity/polar_bear): recortes aproximados
// do corpo, do rosto e da pata — sem folha no pacote, vale o
// procedural.
const BEAR_BODY_CROP: [f32; 4] = [0.0, 26.0 / 64.0, 30.0 / 128.0, 12.0 / 64.0];
const BEAR_FACE_CROP: [f32; 4] = [8.0 / 128.0, 8.0 / 64.0, 10.0 / 128.0, 10.0 / 64.0];
const BEAR_PAW_CROP: [f32; 4] = [40.0 / 128.0, 26.0 / 64.0, 8.0 / 128.0, 14.0 / 64.0];
// Panda 128×64 (entity/panda/panda e brown_panda): recortes
// aproximados do corpo e do rosto.
const PANDA_BODY_CROP: [f32; 4] = [0.0, 28.0 / 64.0, 32.0 / 128.0, 14.0 / 64.0];
const PANDA_FACE_CROP: [f32; 4] = [8.0 / 128.0, 8.0 / 64.0, 14.0 / 128.0, 12.0 / 64.0];
// Hoglin/zoglin 128×64 (entity/hoglin/*) e strider 64×64
// (entity/strider/strider): recortes aproximados de corpo e
// rosto — sem folha no pacote, vale o procedural.
const HOGLIN_BODY_CROP: [f32; 4] = [0.0, 24.0 / 64.0, 28.0 / 128.0, 12.0 / 64.0];
const HOGLIN_FACE_CROP: [f32; 4] = [10.0 / 128.0, 10.0 / 64.0, 12.0 / 128.0, 10.0 / 64.0];
const STRIDER_BODY_CROP: [f32; 4] = [0.0, 20.0 / 64.0, 16.0 / 64.0, 10.0 / 64.0];
const STRIDER_FACE_CROP: [f32; 4] = [8.0 / 64.0, 8.0 / 64.0, 10.0 / 64.0, 9.0 / 64.0];

/// Tiles com equivalente no pacote. Fora daqui (e portanto sempre
/// procedurais): máquinas tech/cinética/armazenamento digital,
/// baú/cama (folha de entidade sem face simples), corpo do dragão e
/// do wither-chefe e o que mais não tiver equivalente direto. Os
/// mobs recortam corpo/cabeça/membros das folhas `entity/…` (com
/// overlay de olhos/avental/lã quando a folha é em camadas).
pub const TILE_SPECS: &[TileSpec] = &[
    tt!(tex::TILE_GRASS_TOP, "block/grass_block_top", TINT_GRASS),
    to!(tex::TILE_GRASS_SIDE, "block/grass_block_side", "block/grass_block_side_overlay", TINT_GRASS),
    t!(tex::TILE_DIRT, "block/dirt"),
    t!(tex::TILE_STONE, "block/stone"),
    t!(tex::TILE_SAND, "block/sand"),
    t!(tex::TILE_LOG_SIDE, "block/oak_log"),
    t!(tex::TILE_LOG_TOP, "block/oak_log_top"),
    tt!(tex::TILE_LEAVES, "block/oak_leaves", TINT_FOLIAGE),
    #[cfg(feature="qa-vine-native")]
    tt!(tex::TILE_VINE,"block/vine",TINT_FOLIAGE),
    t!(tex::TILE_PLANKS, "block/oak_planks"),
    t!(tex::TILE_GLASS, "block/glass"),
    t!(tex::TILE_BEDROCK, "block/bedrock"),
    tt!(tex::TILE_WATER, "block/water_still", TINT_WATER),
    t!(tex::TILE_COBBLESTONE, "block/cobblestone"),
    t!(tex::TILE_DEEPSLATE, "block/deepslate"),
    t!(tex::TILE_GRAVEL, "block/gravel"),
    t!(tex::TILE_COAL_ORE, "block/coal_ore"),
    t!(tex::TILE_COPPER_ORE, "block/copper_ore"),
    t!(tex::TILE_IRON_ORE, "block/iron_ore"),
    t!(tex::TILE_GOLD_ORE, "block/gold_ore"),
    t!(tex::TILE_LAPIS_ORE, "block/lapis_ore"),
    t!(tex::TILE_REDSTONE_ORE, "block/redstone_ore"),
    t!(tex::TILE_DIAMOND_ORE, "block/diamond_ore"),
    t!(tex::TILE_TORCH, "block/torch"),
    t!(tex::TILE_LAVA, "block/lava_still"),
    t!(tex::TILE_CRAFTING_TABLE, "block/crafting_table_side"),
    t!(tex::TILE_CRAFTING_TABLE_TOP, "block/crafting_table_top"),
    t!(tex::TILE_FURNACE, "block/furnace_front"),
    t!(tex::TILE_FURNACE_TOP, "block/furnace_top"),
    t!(tex::TILE_SMOOTH_STONE, "block/smooth_stone"),
    t!(tex::TILE_FARMLAND_TOP, "block/farmland_moist"),
    t!(tex::TILE_FARMLAND_SIDE, "block/dirt"),
    t!(tex::TILE_WHEAT_0, "block/wheat_stage0"),
    t!(tex::TILE_WHEAT_1, "block/wheat_stage2"),
    t!(tex::TILE_WHEAT_2, "block/wheat_stage5"),
    t!(tex::TILE_WHEAT_3, "block/wheat_stage7"),
    t!(tex::TILE_SAPLING, "block/oak_sapling"),
    tc!(tex::TILE_PIG, "entity/pig/pig", QUAD_BODY_SIDE),
    tc!(tex::TILE_PIG_FACE, "entity/pig/pig", FACE_64X32),
    tc!(tex::TILE_ZOMBIE_SKIN, "entity/zombie/zombie", HEAD_SIDE_64),
    tc!(tex::TILE_ZOMBIE_FACE, "entity/zombie/zombie", FACE_64),
    tc!(tex::TILE_ZOMBIE_SHIRT, "entity/zombie/zombie", TORSO_64),
    tc!(tex::TILE_ZOMBIE_PANTS, "entity/zombie/zombie", LEG_64),
    // Orbe de XP: folha 4×4 de quadros cinzas tingidos de verde.
    TileSpec {
        tile: tex::TILE_XP_ORB,
        paths: &["entity/experience_orb"],
        tint: Some([0x8c, 0xff, 0x4d]),
        overlay: None,
        crop: Some([0.0, 0.0, 0.25, 0.25]),
    },
    t!(tex::TILE_WOOL, "block/white_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+0, "block/orange_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+1, "block/magenta_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+2, "block/light_blue_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+3, "block/yellow_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+4, "block/lime_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+5, "block/pink_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+6, "block/gray_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+7, "block/light_gray_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+8, "block/cyan_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+9, "block/purple_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+10, "block/blue_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+11, "block/brown_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+12, "block/green_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+13, "block/red_wool"),
    t!(tex::TILE_COLORED_WOOL_FIRST+14, "block/black_wool"),
    t!(tex::TILE_DANDELION, "block/dandelion"),
    t!(tex::TILE_OBSERVER_FRONT, "block/observer_front"),
    t!(tex::TILE_OBSERVER_BACK, "block/observer_back"),
    t!(tex::TILE_OBSERVER_BACK_ON, "block/observer_back_on"),
    t!(tex::TILE_OBSERVER_SIDE, "block/observer_side"),
    t!(tex::TILE_OBSERVER_TOP, "block/observer_top"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_SIDE,"block/jukebox_side"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_TOP,"block/jukebox_top"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+0,"item/music_disc_13"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+1,"item/music_disc_cat"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+2,"item/music_disc_blocks"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+3,"item/music_disc_chirp"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+4,"item/music_disc_far"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+5,"item/music_disc_mall"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+6,"item/music_disc_mellohi"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+7,"item/music_disc_stal"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+8,"item/music_disc_strad"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+9,"item/music_disc_ward"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+10,"item/music_disc_11"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+11,"item/music_disc_wait"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+12,"item/music_disc_pigstep"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+13,"item/music_disc_otherside"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+14,"item/music_disc_5"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+15,"item/music_disc_relic"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+16,"item/music_disc_creator"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+17,"item/music_disc_creator_music_box"),
    #[cfg(feature="experimental-jukebox")]
    t!(tex::TILE_JUKEBOX_DISC_FIRST+18,"item/music_disc_precipice"),
    t!(tex::TILE_DROPPER_FRONT, "block/dropper_front"),
    t!(tex::TILE_DROPPER_VERTICAL, "block/dropper_front_vertical"),
    t!(tex::TILE_DISPENSER_FRONT, "block/dispenser_front"),
    t!(tex::TILE_DISPENSER_VERTICAL, "block/dispenser_front_vertical"),
    t!(tex::TILE_CAKE_TOP, "block/cake_top"),
    t!(tex::TILE_CAKE_SIDE, "block/cake_side"),
    t!(tex::TILE_CAKE_BOTTOM, "block/cake_bottom"),
    t!(tex::TILE_CAKE_INNER, "block/cake_inner"),
    t!(tex::TILE_DOOR_LOWER, "block/oak_door_bottom"),
    t!(tex::TILE_DOOR_UPPER, "block/oak_door_top"),
    tt!(tex::TILE_REDSTONE_WIRE, "block/redstone_dust_dot", TINT_REDSTONE),
    t!(tex::TILE_REDSTONE_TORCH, "block/redstone_torch"),
    t!(tex::TILE_LEVER, "block/lever"),
    t!(tex::TILE_LAMP_OFF, "block/redstone_lamp"),
    t!(tex::TILE_LAMP_ON, "block/redstone_lamp_on"),
    t!(tex::TILE_PISTON_SIDE, "block/piston_side"),
    t!(tex::TILE_PISTON_FRONT, "block/piston_top"),
    t!(tex::TILE_PISTON_HEAD, "block/piston_top"),
    t!(tex::TILE_BUTTON, "block/stone"),
    tc!(tex::TILE_SHEEP_FACE, "entity/sheep/sheep", FACE_64X32_H6),
    // Lateral da cabeça da ovelha (caixa 6x6x8 em (0,0): lateral em
    // (0,6), 8x6) — pele, não lã.
    tc!(tex::TILE_SHEEP_SKIN, "entity/sheep/sheep", [0.0, 6.0 / 32.0, 8.0 / 64.0, 6.0 / 32.0]),
    tco!(tex::TILE_SHEEP_BODY, "entity/sheep/sheep", "entity/sheep/sheep_fur", QUAD_BODY_SIDE),
    tc!(tex::TILE_SHEEP_LEG, "entity/sheep/sheep", SHEEP_LEG_FRONT),
    t!(tex::TILE_BOOKSHELF, "block/bookshelf"),
    t!(tex::TILE_ENCHANTING_TABLE, "block/enchanting_table_side"),
    t!(tex::TILE_ENCHANTING_TABLE_TOP, "block/enchanting_table_top"),
    t!(tex::TILE_ANVIL, "block/anvil"),
    t!(tex::TILE_ANVIL_TOP, "block/anvil_top"),
    t!(tex::TILE_OBSIDIAN, "block/obsidian"),
    t!(tex::TILE_SUGAR_CANE, "block/sugar_cane"),
    t!(tex::TILE_IRON_BLOCK, "block/iron_block"),
    t!(tex::TILE_NETHERRACK, "block/netherrack"),
    t!(tex::TILE_QUARTZ_ORE, "block/nether_quartz_ore"),
    t!(tex::TILE_GLOWSTONE, "block/glowstone"),
    t!(tex::TILE_SOUL_SAND, "block/soul_sand"),
    t!(tex::TILE_MAGMA, "block/magma"),
    t!(tex::TILE_CRIMSON_STEM, "block/crimson_stem"),
    t!(tex::TILE_CRIMSON_STEM_TOP, "block/crimson_stem_top"),
    t!(tex::TILE_CRIMSON_LEAVES, "block/nether_wart_block"),
    t!(tex::TILE_INFERNAL_FUNGUS, "block/crimson_fungus"),
    t!(tex::TILE_PORTAL, "block/nether_portal"),
    t!(tex::TILE_QUARTZ_BLOCK, "block/quartz_block_side"),
    tc!(tex::TILE_PIG_ZOMBIE, "entity/piglin/zombified_piglin", ARM_FRONT_64),
    tc!(tex::TILE_PIG_ZOMBIE_FACE, "entity/piglin/zombified_piglin", FACE_64),
    tc!(tex::TILE_PIG_ZOMBIE_TORSO, "entity/piglin/zombified_piglin", TORSO_64),
    tc!(tex::TILE_PIG_ZOMBIE_LEGS, "entity/piglin/zombified_piglin", LEG_64),
    t!(tex::TILE_HOPPER, "block/hopper_outside"),
    t!(tex::TILE_COMPOSTER, "block/composter_side"),
    t!(tex::TILE_COMPOSTER_TOP, "block/composter_top"),
    t!(tex::TILE_STRAW, "block/hay_block_side"),
    t!(tex::TILE_GRINDSTONE, "block/grindstone_side"),
    t2!(tex::TILE_LECTERN, "block/lectern_sides", "block/lectern_front"),
    t!(tex::TILE_BREWING_STAND, "block/brewing_stand_base"),
    t!(tex::TILE_DIRT_PATH, "block/dirt_path_top"),
    t!(tex::TILE_EMERALD, "item/emerald"),
    t!(tex::TILE_GOLDEN_APPLE, "item/golden_apple"),
    tc!(tex::TILE_VILLAGER_FACE, "entity/villager/villager", [8.0 / 64.0, 8.0 / 64.0, 8.0 / 64.0, 10.0 / 64.0]),
    // A folha de profissão é só overlay (chapéu + avental): sem a
    // base do tipo por baixo, o recorte do torso saía transparente.
    tco!(tex::TILE_VILLAGER_FARMER, "entity/villager/type/plains", "entity/villager/profession/farmer", VILLAGER_APRON),
    tco!(tex::TILE_VILLAGER_SMITH, "entity/villager/type/plains", "entity/villager/profession/toolsmith", VILLAGER_APRON),
    tco!(tex::TILE_VILLAGER_LIBRARIAN, "entity/villager/type/plains", "entity/villager/profession/librarian", VILLAGER_APRON),
    tco!(tex::TILE_VILLAGER_CLERIC, "entity/villager/type/plains", "entity/villager/profession/cleric", VILLAGER_APRON),
    tco!(tex::TILE_VILLAGER_ROBE, "entity/villager/villager", "entity/villager/type/plains", VILLAGER_ROBE_FRONT),
    tc!(tex::TILE_VILLAGER_SKIN, "entity/villager/villager", VILLAGER_HEAD_SIDE),
    tco!(tex::TILE_VILLAGER_LEGS, "entity/villager/villager", "entity/villager/type/plains", VILLAGER_LEG_FRONT),
    // Golem: folha 128×128, frente da cabeça no canto superior.
    tc!(tex::TILE_GOLEM, "entity/iron_golem/iron_golem", GOLEM_TORSO_FRONT),
    tc!(tex::TILE_GOLEM_FACE, "entity/iron_golem/iron_golem", [8.0 / 128.0, 8.0 / 128.0, 8.0 / 128.0, 10.0 / 128.0]),
    t!(tex::TILE_STONE_BRICKS, "block/stone_bricks"),
    t!(tex::TILE_VOID_STONE, "block/end_stone"),
    t!(tex::TILE_PURPUR, "block/purpur_block"),
    t!(tex::TILE_PURPUR_PILLAR, "block/purpur_pillar"),
    t!(tex::TILE_PURPUR_PILLAR_TOP, "block/purpur_pillar_top"),
    t!(tex::TILE_END_STONE_BRICKS, "block/end_stone_bricks"),
    t!(tex::TILE_END_ROD, "block/end_rod"),
    t!(tex::TILE_MAGENTA_GLASS, "block/magenta_stained_glass"),
    t!(tex::TILE_FINAL_FRAME, "block/end_portal_frame_side"),
    // A textura do encaixe e a do olho são materiais distintos. Um
    // alias aqui faria o resolvedor JSON escolher a camada do olho
    // também no topo das molduras vazias.
    t!(tex::TILE_FINAL_FRAME_EYE, "block/end_portal_frame_eye"),
    t2!(tex::TILE_FINAL_PORTAL, "entity/end_portal", "block/end_portal"),
    t!(tex::TILE_CRYSTAL, "item/end_crystal"),
    t!(tex::TILE_CHORUS_STEM, "block/chorus_plant"),
    t!(tex::TILE_CHORUS_FLOWER, "block/chorus_flower"),
    t!(tex::TILE_INFERNAL_BRICKS, "block/nether_bricks"),
    t!(tex::TILE_DRAGON_EGG, "block/dragon_egg"),
    t2!(tex::TILE_BLAZE_SPAWNER, "block/spawner", "block/mob_spawner"),
    t!(tex::TILE_COBWEB, "block/cobweb"),
    t!(tex::TILE_LEATHER_HORSE_ARMOR, "item/leather_horse_armor"),
    t!(tex::TILE_IRON_HORSE_ARMOR, "item/iron_horse_armor"),
    t!(tex::TILE_GOLDEN_HORSE_ARMOR, "item/golden_horse_armor"),
    t!(tex::TILE_DIAMOND_HORSE_ARMOR, "item/diamond_horse_armor"),
    t!(tex::TILE_SHULKER_SHELL, "item/shulker_shell"),
    t!(tex::TILE_ENDER_PEARL, "item/ender_pearl"),
    t!(tex::TILE_BLAZE_ROD, "item/blaze_rod"),
    t!(tex::TILE_BLAZE_POWDER, "item/blaze_powder"),
    t!(tex::TILE_EYE_OF_ENDER, "item/ender_eye"),
    t!(tex::TILE_CHORUS_FRUIT, "item/chorus_fruit"),
    t!(tex::TILE_POPPED_CHORUS_FRUIT, "item/popped_chorus_fruit"),
    tc!(tex::TILE_ENDERMAN, "entity/enderman/enderman", ENDERMAN_TORSO_FRONT),
    // Os olhos roxos moram na folha emissiva separada.
    tco!(tex::TILE_ENDERMAN_FACE, "entity/enderman/enderman", "entity/enderman/enderman_eyes", FACE_64X32_H6),
    tc!(tex::TILE_BLAZE, "entity/blaze", HEAD_SIDE_64X32),
    tc!(tex::TILE_BLAZE_FACE, "entity/blaze", FACE_64X32),
    tc!(tex::TILE_SPIDER, "entity/spider/spider", SPIDER_BODY_TOP),
    tco!(tex::TILE_SPIDER_FACE, "entity/spider/spider", "entity/spider_eyes", SPIDER_FACE),
    tc!(tex::TILE_RABBIT, "entity/rabbit/brown", RABBIT_BODY_SIDE),
    tc!(tex::TILE_RABBIT_FACE, "entity/rabbit/brown", RABBIT_FACE),
    tc!(tex::TILE_GHAST, "entity/ghast/ghast", GHAST_SIDE),
    tc!(tex::TILE_GHAST_FACE, "entity/ghast/ghast", GHAST_FACE),
    t!(tex::TILE_STAR, "item/nether_star"),
    t!(tex::TILE_SNOW, "block/snow"),
    t!(tex::TILE_ICE, "block/ice"),
    t!(tex::TILE_CACTUS_SIDE, "block/cactus_side"),
    t!(tex::TILE_CACTUS_TOP, "block/cactus_top"),
    t!(tex::TILE_DEAD_BUSH, "block/dead_bush"),
    t!(tex::TILE_SPRUCE_LOG_SIDE, "block/spruce_log"),
    t!(tex::TILE_SPRUCE_LOG_TOP, "block/spruce_log_top"),
    tt!(tex::TILE_SPRUCE_LEAVES, "block/spruce_leaves", TINT_SPRUCE),
    t!(tex::TILE_JUNGLE_LOG_SIDE, "block/jungle_log"),
    tt!(tex::TILE_JUNGLE_LEAVES, "block/jungle_leaves", TINT_FOLIAGE),
    t!(tex::TILE_ACACIA_LOG_SIDE, "block/acacia_log"),
    tt!(tex::TILE_ACACIA_LEAVES, "block/acacia_leaves", TINT_FOLIAGE),
    t!(tex::TILE_SANDSTONE_SIDE, "block/sandstone"),
    t!(tex::TILE_SANDSTONE_TOP, "block/sandstone_top"),
    t!(tex::TILE_TNT_SIDE, "block/tnt_side"),
    t!(tex::TILE_TNT_TOP, "block/tnt_top"),
    t2!(tex::TILE_PRESSURE_PLATE, "block/stone_pressure_plate", "block/stone"),
    t!(tex::TILE_CAULDRON_SIDE, "block/cauldron_side"),
    t!(tex::TILE_CAULDRON_TOP, "block/cauldron_top"),
    t!(tex::TILE_MOSSY_COBBLESTONE, "block/mossy_cobblestone"),
    t!(tex::TILE_SPRUCE_PLANKS, "block/spruce_planks"),
    TileSpec {
        tile: tex::TILE_TALL_GRASS,
        paths: &["block/short_grass", "block/grass", "block/tall_grass_top"],
        tint: Some(TINT_GRASS),
        overlay: None,
        crop: None,
    },
    t2!(tex::TILE_FLOWER, "block/poppy", "block/red_flower"),
    t!(tex::TILE_NETHER_WART_0, "block/nether_wart_stage0"),
    t!(tex::TILE_NETHER_WART_1, "block/nether_wart_stage1"),
    t!(tex::TILE_NETHER_WART_2, "block/nether_wart_stage2"),
    t!(tex::TILE_NETHER_WART_3, "block/nether_wart_stage2"),
    t!(tex::TILE_CARROT_0, "block/carrots_stage0"),
    t!(tex::TILE_CARROT_1, "block/carrots_stage1"),
    t!(tex::TILE_CARROT_2, "block/carrots_stage2"),
    t!(tex::TILE_CARROT_3, "block/carrots_stage3"),
    tt!(tex::TILE_MELON_STEM_0, "block/melon_stem", TINT_FOLIAGE),
    tt!(tex::TILE_MELON_STEM_1, "block/melon_stem", TINT_FOLIAGE),
    tt!(tex::TILE_MELON_STEM_2, "block/melon_stem", TINT_FOLIAGE),
    tt!(tex::TILE_MELON_STEM_3, "block/attached_melon_stem", TINT_FOLIAGE),
    t!(tex::TILE_MELON_SIDE, "block/melon_side"),
    t!(tex::TILE_MELON_TOP, "block/melon_top"),
    t!(tex::TILE_GLASS_BOTTLE, "item/glass_bottle"),
    to!(tex::TILE_WATER_BOTTLE, "item/potion", "item/potion_overlay", [0x38, 0x5d, 0xc6]),
    t!(tex::TILE_NETHER_WART_ITEM, "item/nether_wart"),
    t!(tex::TILE_SPIDER_EYE, "item/spider_eye"),
    t!(tex::TILE_FERMENTED_SPIDER_EYE, "item/fermented_spider_eye"),
    t!(tex::TILE_GHAST_TEAR, "item/ghast_tear"),
    t!(tex::TILE_GLISTENING_MELON, "item/glistering_melon_slice"),
    t!(tex::TILE_GOLDEN_CARROT, "item/golden_carrot"),
    t!(tex::TILE_RABBIT_FOOT, "item/rabbit_foot"),
    t!(tex::TILE_CARROT_ITEM, "item/carrot"),
    t!(tex::TILE_MELON_SLICE, "item/melon_slice"),
    t!(tex::TILE_MELON_SEEDS, "item/melon_seeds"),
    t!(tex::TILE_MAGMA_CREAM, "item/magma_cream"),
    t!(tex::TILE_SLIME_BALL,"item/slime_ball"),
    t!(tex::TILE_PUFFERFISH, "item/pufferfish"),
    t!(tex::TILE_RAW_RABBIT, "item/rabbit"),
    t!(tex::TILE_COOKED_RABBIT, "item/cooked_rabbit"),
    t!(tex::TILE_STRING, "item/string"),
    tc!(tex::TILE_WITHER_SKULL, "entity/skeleton/wither_skeleton", FACE_64X32),
    t!(tex::TILE_BEACON_SIDE, "block/beacon"),
    t!(tex::TILE_BEACON_TOP, "block/beacon"),
    t!(tex::TILE_NETHER_STAR, "item/nether_star"),
    t!(tex::TILE_ELYTRA, "item/elytra"),
    t!(tex::TILE_FIREWORK, "item/firework_rocket"),
    t!(tex::TILE_BONE, "item/bone"),
    t!(tex::TILE_GOLD_BLOCK, "block/gold_block"),
    t!(tex::TILE_DIAMOND_BLOCK, "block/diamond_block"),
    t!(tex::TILE_EMERALD_BLOCK, "block/emerald_block"),
    t!(tex::TILE_PORTA_FERRO, "block/iron_door_bottom"),
    t!(tex::TILE_PORTA_FERRO_TOPO, "block/iron_door_top"),
    #[cfg(feature="qa-redstone-block")]
    t!(tex::TILE_REDSTONE_BLOCK, "block/redstone_block"),
    tc!(tex::TILE_WITHER_SKELETON, "entity/skeleton/wither_skeleton", WITHER_ARM),
    tc!(tex::TILE_WITHER_SKELETON_FACE, "entity/skeleton/wither_skeleton", FACE_64X32),
    tc!(tex::TILE_WITHER_BOSS_FACE, "entity/wither/wither", FACE_64),
    t!(tex::TILE_CRACK_0, "block/destroy_stage_0"),
    t!(tex::TILE_CRACK_1, "block/destroy_stage_3"),
    t!(tex::TILE_CRACK_2, "block/destroy_stage_6"),
    t!(tex::TILE_CRACK_3, "block/destroy_stage_9"),
    // Faces de modelo de bloco (v-modelos-bloco).
    t!(tex::TILE_FURNACE_SIDE, "block/furnace_side"),
    t!(tex::TILE_SMOKER_SIDE, "block/smoker_side"),
    t!(tex::TILE_SMOKER_TOP, "block/smoker_top"),
    t!(tex::TILE_CRAFTING_TABLE_FRONT, "block/crafting_table_front"),
    t!(tex::TILE_PISTON_BOTTOM, "block/piston_bottom"),
    t!(tex::TILE_PISTON_INNER, "block/piston_inner"),
    t!(tex::TILE_COMPOSTER_BOTTOM, "block/composter_bottom"),
    t!(tex::TILE_COMPOSTER_COMPOST, "block/composter_compost"),
    t!(tex::TILE_HOPPER_TOP, "block/hopper_top"),
    t!(tex::TILE_HOPPER_INSIDE, "block/hopper_inside"),
    t!(tex::TILE_CAULDRON_INNER, "block/cauldron_inner"),
    t!(tex::TILE_CAULDRON_BOTTOM, "block/cauldron_bottom"),
    t!(tex::TILE_LECTERN_FRONT, "block/lectern_front"),
    t!(tex::TILE_LECTERN_TOP, "block/lectern_top"),
    t!(tex::TILE_LECTERN_BASE, "block/lectern_base"),
    t!(tex::TILE_GRINDSTONE_PIVOT, "block/grindstone_pivot"),
    t!(tex::TILE_GRINDSTONE_ROUND, "block/grindstone_round"),
    t!(tex::TILE_BREWING_STAND_SIDE, "block/brewing_stand"),
    t!(tex::TILE_ENCHANTING_TABLE_BOTTOM, "block/enchanting_table_bottom"),
    t!(tex::TILE_CACTUS_BOTTOM, "block/cactus_bottom"),
    t!(tex::TILE_DIRT_PATH_SIDE, "block/dirt_path_side"),
    t!(tex::TILE_FARMLAND_DRY, "block/farmland"),
    t!(tex::TILE_REDSTONE_TORCH_OFF, "block/redstone_torch_off"),
    t!(tex::TILE_CHIPPED_ANVIL_TOP, "block/chipped_anvil_top"),
    t!(tex::TILE_DAMAGED_ANVIL_TOP, "block/damaged_anvil_top"),
    t!(tex::TILE_END_PORTAL_FRAME_TOP, "block/end_portal_frame_top"),
    tt!(tex::TILE_REDSTONE_DUST_LINE, "block/redstone_dust_line0", TINT_REDSTONE),
    t!(tex::TILE_REDSTONE_DUST_OVERLAY, "block/redstone_dust_overlay"),
    t!(tex::TILE_DARK_OAK_LOG_SIDE, "block/dark_oak_log"),
    // Jardim pálido: texturas dos arquivos do jogador, fallback
    // procedural quando o arquivo não existe.
    t!(tex::TILE_PALE_OAK_LOG_SIDE, "block/pale_oak_log"),
    t!(tex::TILE_PALE_OAK_LOG_TOP, "block/pale_oak_log_top"),
    t!(tex::TILE_PALE_OAK_LEAVES, "block/pale_oak_leaves"),
    t!(tex::TILE_PALE_OAK_PLANKS, "block/pale_oak_planks"),
    t!(tex::TILE_PALE_MOSS, "block/pale_moss_block"),
    t!(tex::TILE_CREAKING_HEART, "block/creaking_heart"),
    t!(tex::TILE_PALE_STRIPPED_SIDE, "block/stripped_pale_oak_log"),
    t!(tex::TILE_PALE_STRIPPED_TOP, "block/stripped_pale_oak_log_top"),
    t!(tex::TILE_PALE_DOOR_BOTTOM, "block/pale_oak_door_bottom"),
    t!(tex::TILE_PALE_DOOR_TOP, "block/pale_oak_door_top"),
    t!(tex::TILE_PALE_TRAPDOOR, "block/pale_oak_trapdoor"),
    t!(tex::TILE_PALE_DOOR_ITEM, "item/pale_oak_door"),
    t!(tex::TILE_RESIN_CLUMP, "block/resin_clump"),
    t!(tex::TILE_RESIN_BRICKS, "block/resin_bricks"),
    t!(tex::TILE_RESIN_BLOCK, "block/resin_block"),
    t!(tex::TILE_RESIN_BRICK_ITEM, "item/resin_brick"),
    t!(tex::TILE_PALE_HANGING_MOSS, "block/pale_hanging_moss"),
    t!(tex::TILE_PALE_MOSS_CARPET, "block/pale_moss_carpet"),
    t!(tex::TILE_EYEBLOSSOM_CLOSED, "block/closed_eyeblossom"),
    t!(tex::TILE_EYEBLOSSOM_OPEN, "block/open_eyeblossom"),
    t!(tex::TILE_PALE_SAPLING, "block/pale_oak_sapling"),
    t!(tex::TILE_PALE_SIGN_ITEM, "item/pale_oak_sign"),
    // Novos minérios: esmeralda e variantes de ardósia.
    t!(tex::TILE_EMERALD_ORE, "block/emerald_ore"),
    t!(tex::TILE_DEEPSLATE_COAL_ORE, "block/deepslate_coal_ore"),
    t!(tex::TILE_DEEPSLATE_COPPER_ORE, "block/deepslate_copper_ore"),
    t!(tex::TILE_DEEPSLATE_IRON_ORE, "block/deepslate_iron_ore"),
    t!(tex::TILE_DEEPSLATE_GOLD_ORE, "block/deepslate_gold_ore"),
    t!(tex::TILE_DEEPSLATE_LAPIS_ORE, "block/deepslate_lapis_ore"),
    t!(tex::TILE_DEEPSLATE_REDSTONE_ORE, "block/deepslate_redstone_ore"),
    t!(tex::TILE_DEEPSLATE_DIAMOND_ORE, "block/deepslate_diamond_ore"),
    t!(tex::TILE_DEEPSLATE_EMERALD_ORE, "block/deepslate_emerald_ore"),
    // Blocos faltantes (v12): alçapão, lanterna e trilho reto/curva.
    t!(tex::TILE_OAK_TRAPDOOR, "block/oak_trapdoor"),
    t!(tex::TILE_LANTERN, "block/lantern"),
    t!(tex::TILE_RAIL, "block/rail"),
    t!(tex::TILE_RAIL_CORNER, "block/rail_corner"),
    // Mobs restantes (1090..=1096): recorte das folhas de
    // entidade, como porco/coelho/ghasts acima. Os itens da faixa
    // (chifre 1097, balde de axolote 1098) são exatos e moram em
    // EXTRA_EXACT_TILES, como os outros baldes.
    tc!(tex::TILE_ALLAY_BODY, "entity/allay/allay", ALLAY_TORSO_FRONT),
    tc!(tex::TILE_ALLAY_FACE, "entity/allay/allay", ALLAY_FACE),
    tc!(tex::TILE_ALLAY_WING, "entity/allay/allay", ALLAY_WING),
    tc!(tex::TILE_AXOLOTL_BODY, "entity/axolotl/axolotl_lucy", AXOLOTL_BODY_SIDE),
    tc!(tex::TILE_AXOLOTL_FACE, "entity/axolotl/axolotl_lucy", AXOLOTL_FACE),
    tc!(tex::TILE_GOAT_BODY, "entity/goat/goat", GOAT_BODY_SIDE),
    tc!(tex::TILE_GOAT_FACE, "entity/goat/goat", GOAT_FACE),
    // Tartaruga (1193..=1203): itens/blocos exatos em
    // EXTRA_EXACT_TILES; corpo/casco/rosto recortados da folha.
    tc!(tex::TILE_TURTLE_BODY, "entity/turtle/big_sea_turtle", TURTLE_BODY_CROP),
    // Golfinho (1204..=1207): recortes da folha entity/dolphin.
    tc!(tex::TILE_DOLPHIN_BODY, "entity/dolphin", DOLPHIN_BODY_CROP),
    tc!(tex::TILE_DOLPHIN_BELLY, "entity/dolphin", DOLPHIN_BELLY_CROP),
    tc!(tex::TILE_DOLPHIN_FACE, "entity/dolphin", DOLPHIN_FACE_CROP),
    tc!(tex::TILE_DOLPHIN_FIN, "entity/dolphin", DOLPHIN_FIN_CROP),
    // Raposa (1259..=1264): recortes das folhas entity/fox/*.
    tc!(tex::TILE_RAPOSA_CORPO, "entity/fox/fox", FOX_BODY_CROP),
    tc!(tex::TILE_RAPOSA_ROSTO, "entity/fox/fox", FOX_FACE_CROP),
    tc!(tex::TILE_RAPOSA_CAUDA, "entity/fox/fox", FOX_TAIL_CROP),
    tc!(tex::TILE_RAPOSA_NEVE_CORPO, "entity/fox/snow_fox", FOX_BODY_CROP),
    tc!(tex::TILE_RAPOSA_NEVE_ROSTO, "entity/fox/snow_fox", FOX_FACE_CROP),
    tc!(tex::TILE_RAPOSA_NEVE_CAUDA, "entity/fox/snow_fox", FOX_TAIL_CROP),
    // Urso polar (1265..=1267): recortes da folha entity/polar_bear.
    tc!(tex::TILE_URSO_CORPO, "entity/polar_bear", BEAR_BODY_CROP),
    tc!(tex::TILE_URSO_ROSTO, "entity/polar_bear", BEAR_FACE_CROP),
    tc!(tex::TILE_URSO_PATA, "entity/polar_bear", BEAR_PAW_CROP),
    // Panda/bambu (1268..=1280): blocos/itens exatos do pacote
    // e recortes das folhas entity/panda/*.
    t!(tex::TILE_BAMBU_CAULE, "block/bamboo_stalk"),
    t!(tex::TILE_BAMBU_FOLHAS, "block/bamboo_large_leaves"),
    t!(tex::TILE_BAMBU_ITEM, "item/bamboo"),
    t!(tex::TILE_ANDAIME_LADO, "block/scaffolding_side"),
    t!(tex::TILE_ANDAIME_TOPO, "block/scaffolding_top"),
    t!(tex::TILE_BAMBU_TABUAS, "block/bamboo_planks"),
    t!(tex::TILE_BAMBU_MOSAICO, "block/bamboo_mosaic"),
    t!(tex::TILE_BAMBU_BLOCO, "block/bamboo_block"),
    t!(tex::TILE_PODZOL_TOPO, "block/podzol_top"),
    tc!(tex::TILE_PANDA_CORPO, "entity/panda/panda", PANDA_BODY_CROP),
    tc!(tex::TILE_PANDA_ROSTO, "entity/panda/panda", PANDA_FACE_CROP),
    tc!(tex::TILE_PANDA_MARROM_CORPO, "entity/panda/brown_panda", PANDA_BODY_CROP),
    tc!(tex::TILE_PANDA_MARROM_ROSTO, "entity/panda/brown_panda", PANDA_FACE_CROP),
    // Fauna infernal (1281..=1292): folhas do pacote do David.
    tc!(tex::TILE_HOGLIN_CORPO, "entity/hoglin/hoglin", HOGLIN_BODY_CROP),
    tc!(tex::TILE_HOGLIN_ROSTO, "entity/hoglin/hoglin", HOGLIN_FACE_CROP),
    tc!(tex::TILE_ZOGLIN_CORPO, "entity/hoglin/zoglin", HOGLIN_BODY_CROP),
    tc!(tex::TILE_ZOGLIN_ROSTO, "entity/hoglin/zoglin", HOGLIN_FACE_CROP),
    tc!(tex::TILE_STRIDER_CORPO, "entity/strider/strider", STRIDER_BODY_CROP),
    tc!(tex::TILE_STRIDER_ROSTO, "entity/strider/strider", STRIDER_FACE_CROP),
    t!(tex::TILE_FUNGO_DISTORCIDO, "block/warped_fungus"),
    t!(tex::TILE_VARA_FUNGO, "item/warped_fungus_on_a_stick"),
    t!(tex::TILE_MACHADO_OURO, "item/golden_axe"),
    t!(tex::TILE_FLECHA_ESPECTRAL, "item/spectral_arrow"),
    t!(tex::TILE_CARGA_FOGO, "item/fire_charge"),
    t!(tex::TILE_TIJOLO_NETHER, "item/nether_brick"),
    // Cerco a vila (1293..=1295): sino e folha do devastador.
    tc!(tex::TILE_SINO, "entity/bell/bell_body", [0.0, 0.0, 0.5, 0.5]),
    tc!(tex::TILE_DEVASTADOR_CORPO, "entity/ravager", [0.0, 0.25, 0.25, 0.25]),
    tc!(tex::TILE_DEVASTADOR_ROSTO, "entity/ravager", [0.06, 0.06, 0.12, 0.12]),
    // Condutor oceanico (1296..=1297): base e olho aberto da
    // instalacao local; sem o arquivo, fica o fallback procedural.
    t!(tex::TILE_CONDUTOR_BASE, "block/conduit_base"),
    t!(tex::TILE_CONDUTOR_NUCLEO, "entity/conduit/open_eye"),
    tc!(tex::TILE_TURTLE_SHELL, "entity/turtle/big_sea_turtle", TURTLE_SHELL_CROP),
    tc!(tex::TILE_TURTLE_FACE, "entity/turtle/big_sea_turtle", TURTLE_FACE_CROP),
    to!(tex::TILE_TURTLE_POTION, "item/potion", "item/potion_overlay", [0x4d, 0x8c, 0x85]),
    to!(tex::TILE_TURTLE_POTION_SPLASH, "item/splash_potion", "item/potion_overlay", [0x4d, 0x8c, 0x85]),
];

// Materiais importados em resolução nativa, acessíveis tanto no
// atlas quanto no resolvedor de modelos (uma tabela, não dois mapas).
const EXTRA_EXACT_TILES: &[(u16, &str)] = &[
    #[cfg(feature="qa-end-chorus-runtime")]
    (tex::TILE_CHORUS_MATURE,"block/chorus_flower_dead"),

    #[cfg(feature="qa-composter-common-mesh")]
    (tex::TILE_COMPOSTER_READY,"block/composter_ready"),
    #[cfg(feature="qa-lily-pad")]
    (tex::TILE_LILY_PAD,"block/lily_pad"),
    #[cfg(feature="qa-local-log-ends")]
    (tex::TILE_JUNGLE_LOG_TOP,"block/jungle_log_top"),
    #[cfg(feature="qa-local-log-ends")]
    (tex::TILE_ACACIA_LOG_TOP,"block/acacia_log_top"),
    (tex::TILE_ARMADILLO_SCUTE,"item/armadillo_scute"),(tex::TILE_BRUSH,"item/brush"),
    (tex::TILE_TURTLE_SCUTE,"item/scute"),(tex::TILE_TURTLE_HELMET,"item/turtle_helmet"),
    (tex::TILE_TURTLE_EGG_FIRST,"block/turtle_egg"),
    (tex::TILE_TURTLE_EGG_FIRST+1,"block/turtle_egg_slightly_cracked"),
    (tex::TILE_TURTLE_EGG_FIRST+2,"block/turtle_egg_very_cracked"),
    (tex::TILE_SEAGRASS,"block/seagrass"),
    (tex::TILE_WOLF_ARMOR_ITEM,"item/wolf_armor"),
    (tex::TILE_POTATO_CROP_0, "block/potatoes_stage0"),
    (tex::TILE_POTATO_CROP_0 + 1, "block/potatoes_stage1"),
    (tex::TILE_POTATO_CROP_0 + 2, "block/potatoes_stage2"),
    (tex::TILE_POTATO_CROP_LAST, "block/potatoes_stage3"),
    (tex::TILE_POTATO_ITEM, "item/potato"),
    (tex::TILE_BAKED_POTATO, "item/baked_potato"),
    (tex::TILE_BROWN_MUSHROOM, "block/brown_mushroom"),
    (tex::TILE_RED_MUSHROOM, "block/red_mushroom"),
    (tex::TILE_BOWL, "item/bowl"),
    (tex::TILE_MUSHROOM_STEW, "item/mushroom_stew"),
    (tex::TILE_RABBIT_STEW,"item/rabbit_stew"),
    (tex::TILE_PUMPKIN_PIE,"item/pumpkin_pie"),
    (tex::TILE_POISONOUS_POTATO,"item/poisonous_potato"),
    (tex::TILE_COCOA_STAGE_0,"block/cocoa_stage0"),
    (tex::TILE_COCOA_STAGE_0+1,"block/cocoa_stage1"),
    (tex::TILE_COCOA_STAGE_LAST,"block/cocoa_stage2"),
    (tex::TILE_COCOA_BEANS,"item/cocoa_beans"),
    (tex::TILE_COOKIE,"item/cookie"),
    (tex::TILE_SWEET_BERRY_FIRST,"block/sweet_berry_bush_stage0"),
    (tex::TILE_SWEET_BERRY_FIRST+1,"block/sweet_berry_bush_stage1"),
    (tex::TILE_SWEET_BERRY_FIRST+2,"block/sweet_berry_bush_stage2"),
    (tex::TILE_SWEET_BERRY_FIRST+3,"block/sweet_berry_bush_stage3"),
    (tex::TILE_SWEET_BERRIES,"item/sweet_berries"),
    (tex::TILE_CAVE_VINE_FIRST,"block/cave_vines"),
    (tex::TILE_CAVE_VINE_FIRST+1,"block/cave_vines_lit"),
    (tex::TILE_CAVE_VINE_FIRST+2,"block/cave_vines_plant"),
    (tex::TILE_CAVE_VINE_FIRST+3,"block/cave_vines_plant_lit"),
    (tex::TILE_GLOW_BERRIES,"item/glow_berries"),
    (tex::TILE_SMOOTH_BASALT_SIDE,"block/smooth_basalt"),
    (tex::TILE_SMOOTH_BASALT_TOP,"block/smooth_basalt_top"),
    (tex::TILE_CALCITE,"block/calcite"),
    (tex::TILE_AMETHYST_BLOCK,"block/amethyst_block"),
    (tex::TILE_BUDDING_AMETHYST,"block/budding_amethyst"),
    (tex::TILE_TINTED_GLASS,"block/tinted_glass"),
    (tex::TILE_DRIPSTONE_BLOCK,"block/dripstone_block"),
    (tex::TILE_POINTED_FIRST,"block/pointed_dripstone_up_tip"),
    (tex::TILE_POINTED_FIRST+1,"block/pointed_dripstone_up_frustum"),
    (tex::TILE_POINTED_FIRST+2,"block/pointed_dripstone_up_middle"),
    (tex::TILE_POINTED_FIRST+3,"block/pointed_dripstone_up_base"),
    (tex::TILE_POINTED_FIRST+4,"block/pointed_dripstone_down_tip"),
    (tex::TILE_POINTED_FIRST+5,"block/pointed_dripstone_down_frustum"),
    (tex::TILE_POINTED_FIRST+6,"block/pointed_dripstone_down_middle"),
    (tex::TILE_POINTED_FIRST+7,"block/pointed_dripstone_down_base"),
    (tex::TILE_MOSS_BLOCK,"block/moss_block"),
    (tex::TILE_MOSS_CARPET,"block/moss_block"),
    (tex::TILE_ROOTED_DIRT,"block/rooted_dirt"),
    (tex::TILE_HANGING_ROOTS,"block/hanging_roots"),
    (tex::TILE_AZALEA_TOP,"block/azalea_top"),
    (tex::TILE_AZALEA_SIDE,"block/azalea_side"),
    (tex::TILE_FLOWERING_AZALEA_TOP,"block/flowering_azalea_top"),
    (tex::TILE_FLOWERING_AZALEA_SIDE,"block/flowering_azalea_side"),
    (tex::TILE_AZALEA_LEAVES,"block/azalea_leaves"),
    (tex::TILE_FLOWERING_AZALEA_LEAVES,"block/flowering_azalea_leaves"),
    (tex::TILE_SPORE_BLOSSOM,"block/spore_blossom"),
    (tex::TILE_SPORE_BLOSSOM_BASE,"block/spore_blossom_base"),
    (tex::TILE_BIG_DRIPLEAF_TOP,"block/big_dripleaf_top"),
    (tex::TILE_BIG_DRIPLEAF_SIDE,"block/big_dripleaf_side"),
    (tex::TILE_BIG_DRIPLEAF_STEM,"block/big_dripleaf_stem"),
    (tex::TILE_SMALL_DRIPLEAF_TOP,"block/small_dripleaf_top"),
    (tex::TILE_SMALL_DRIPLEAF_SIDE,"block/small_dripleaf_side"),
    (tex::TILE_SMALL_DRIPLEAF_STEM_TOP,"block/small_dripleaf_stem_top"),
    (tex::TILE_SMALL_DRIPLEAF_STEM_BOTTOM,"block/small_dripleaf_stem_bottom"),
    (tex::TILE_AMETHYST_BUD_FIRST,"block/small_amethyst_bud"),
    (tex::TILE_AMETHYST_BUD_FIRST+1,"block/medium_amethyst_bud"),
    (tex::TILE_AMETHYST_BUD_FIRST+2,"block/large_amethyst_bud"),
    (tex::TILE_AMETHYST_BUD_FIRST+3,"block/amethyst_cluster"),
    (tex::TILE_AMETHYST_SHARD,"item/amethyst_shard"),
    (tex::TILE_SPYGLASS,"item/spyglass"),
    (tex::TILE_BLACKSTONE,"block/blackstone"),
    (tex::TILE_POLISHED_BLACKSTONE,"block/polished_blackstone"),
    (tex::TILE_POLISHED_BLACKSTONE_BRICKS,"block/polished_blackstone_bricks"),
    (tex::TILE_CRACKED_POLISHED_BLACKSTONE_BRICKS,"block/cracked_polished_blackstone_bricks"),
    (tex::TILE_CHISELED_POLISHED_BLACKSTONE,"block/chiseled_polished_blackstone"),
    (tex::TILE_BASALT_SIDE,"block/basalt_side"),
    (tex::TILE_BASALT_TOP,"block/basalt_top"),
    (tex::TILE_GILDED_BLACKSTONE,"block/gilded_blackstone"),
    (tex::TILE_SOUL_LANTERN,"block/soul_lantern"),
    (tex::TILE_PRISMARINE,"block/prismarine"),
    (tex::TILE_PRISMARINE_BRICKS,"block/prismarine_bricks"),
    (tex::TILE_DARK_PRISMARINE,"block/dark_prismarine"),
    (tex::TILE_SEA_LANTERN,"block/sea_lantern"),
    (tex::TILE_SPONGE,"block/sponge"),
    (tex::TILE_WET_SPONGE,"block/wet_sponge"),
    (tex::TILE_PRISMARINE_SHARD,"item/prismarine_shard"),
    (tex::TILE_PRISMARINE_CRYSTALS,"item/prismarine_crystals"),
    (tex::TILE_IRON_BARS,"block/iron_bars"),
    (tex::TILE_CRYING_OBSIDIAN,"block/crying_obsidian"),
    (tex::TILE_MOSSY_STONE_BRICKS,"block/mossy_stone_bricks"),
    (tex::TILE_CHISELED_STONE_BRICKS,"block/chiseled_stone_bricks"),
    (tex::TILE_DARK_OAK_PLANKS,"block/dark_oak_planks"),
    (tex::TILE_CROSSBOW,"item/crossbow_standby"),
    (tex::TILE_HEART_OF_THE_SEA,"item/heart_of_the_sea"),
    (tex::TILE_DARK_OAK_PLANKS_MANSION,"block/dark_oak_planks"),
    (tex::TILE_TOTEM,"item/totem_of_undying"),
    (tex::TILE_CHISELED_SANDSTONE,"block/chiseled_sandstone"),
    (tex::TILE_CUT_SANDSTONE,"block/cut_sandstone"),
    (tex::TILE_SMOOTH_SANDSTONE,"block/smooth_sandstone"),
    (tex::TILE_PACKED_ICE,"block/packed_ice"),
    (tex::TILE_RED_CARPET,"block/red_wool"),
    (tex::TILE_BONE_BLOCK,"block/bone_block_side"),
    (tex::TILE_CRACKED_STONE_BRICKS,"block/cracked_stone_bricks"),
    (tex::TILE_ORANGE_TERRACOTTA,"block/orange_terracotta"),
    (tex::TILE_BLUE_TERRACOTTA,"block/blue_terracotta"),
    (tex::TILE_TREASURE_MAP,"item/filled_map"),
    (tex::TILE_NAUTILUS_SHELL,"item/nautilus_shell"),
    (tex::TILE_SUSPICIOUS_SAND_FIRST+0,"block/suspicious_sand_0"),
    (tex::TILE_SUSPICIOUS_SAND_FIRST+1,"block/suspicious_sand_1"),
    (tex::TILE_SUSPICIOUS_SAND_FIRST+2,"block/suspicious_sand_2"),
    (tex::TILE_SUSPICIOUS_SAND_FIRST+3,"block/suspicious_sand_3"),
    (tex::TILE_SUSPICIOUS_GRAVEL_FIRST+0,"block/suspicious_gravel_0"),
    (tex::TILE_SUSPICIOUS_GRAVEL_FIRST+1,"block/suspicious_gravel_1"),
    (tex::TILE_SUSPICIOUS_GRAVEL_FIRST+2,"block/suspicious_gravel_2"),
    (tex::TILE_SUSPICIOUS_GRAVEL_FIRST+3,"block/suspicious_gravel_3"),
    (tex::TILE_DECORATED_POT_SIDE,"block/decorated_pot_side"),
    (tex::TILE_DECORATED_POT_TOP,"block/decorated_pot_top"),
    (tex::TILE_SHERD_FIRST+0,"item/angler_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+1,"item/archer_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+2,"item/arms_up_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+3,"item/blade_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+4,"item/brewer_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+5,"item/burn_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+6,"item/danger_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+7,"item/explorer_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+8,"item/flow_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+9,"item/friend_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+10,"item/guster_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+11,"item/heart_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+12,"item/heartbreak_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+13,"item/howl_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+14,"item/miner_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+15,"item/mourner_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+16,"item/plenty_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+17,"item/prize_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+18,"item/scrape_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+19,"item/sheaf_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+20,"item/shelter_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+21,"item/skull_pottery_sherd"),
    (tex::TILE_SHERD_FIRST+22,"item/snort_pottery_sherd"),
    (tex::TILE_MUD_BRICKS,"block/mud_bricks"),
    (tex::TILE_PACKED_MUD,"block/packed_mud"),
    (tex::TILE_TERRACOTTA,"block/terracotta"),
    (tex::TILE_COARSE_DIRT,"block/coarse_dirt"),
    (tex::TILE_MUD,"block/mud"),
    (tex::TILE_SUSPICIOUS_STEW,"item/suspicious_stew"),
    (tex::TILE_RELIC_DISC,"item/music_disc_relic"),
    (tex::TILE_TRIM_FIRST,"item/wayfinder_armor_trim_smithing_template"),
    (tex::TILE_TRIM_FIRST+1,"item/raiser_armor_trim_smithing_template"),
    (tex::TILE_TRIM_FIRST+2,"item/shaper_armor_trim_smithing_template"),
    (tex::TILE_TRIM_FIRST+3,"item/host_armor_trim_smithing_template"),
    (tex::TILE_CANDLE,"block/candle"),
    (tex::TILE_LEAD,"item/lead"),
    // Itens dos mobs restantes (1097..=1098), exatos como os
    // baldes de peixe abaixo. O chifre também veste os chifres
    // da cabra no modelo (uso duplo já existente no procedural).
    (tex::TILE_GOAT_HORN,"item/goat_horn"),
    (tex::TILE_AXOLOTL_BUCKET,"item/axolotl_bucket"),
    (tex::TILE_SMITHING_TABLE_TOP,"block/smithing_table_top"),
    (tex::TILE_SMITHING_TABLE_SIDE,"block/smithing_table_side"),
    (tex::TILE_SMITHING_TABLE_FRONT,"block/smithing_table_front"),
    (tex::TILE_ANCIENT_DEBRIS,"block/ancient_debris_side"),
    (tex::TILE_NETHERITE_SCRAP,"item/netherite_scrap"),
    (tex::TILE_NETHERITE_INGOT,"item/netherite_ingot"),
    (tex::TILE_TRIM2_FIRST,"item/netherite_upgrade_smithing_template"),
    (tex::TILE_TRIM2_FIRST+1,"item/coast_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+2,"item/dune_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+3,"item/eye_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+4,"item/silence_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+5,"item/tide_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+6,"item/vex_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+7,"item/ward_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+8,"item/wild_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+9,"item/rib_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+10,"item/sentry_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+11,"item/spire_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+12,"item/flow_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+13,"item/bolt_armor_trim_smithing_template"),
    (tex::TILE_TRIM2_FIRST+14,"item/snout_armor_trim_smithing_template"),
    (tex::TILE_DIAMOND_HELMET,"item/diamond_helmet"),
    (tex::TILE_DIAMOND_CHESTPLATE,"item/diamond_chestplate"),
    (tex::TILE_DIAMOND_LEGGINGS,"item/diamond_leggings"),
    (tex::TILE_DIAMOND_BOOTS,"item/diamond_boots"),
    (tex::TILE_NETHERITE_HELMET,"item/netherite_helmet"),
    (tex::TILE_NETHERITE_CHESTPLATE,"item/netherite_chestplate"),
    (tex::TILE_NETHERITE_LEGGINGS,"item/netherite_leggings"),
    (tex::TILE_NETHERITE_BOOTS,"item/netherite_boots"),
    (tex::TILE_LEATHER_HELMET,"item/leather_helmet"),
    (tex::TILE_LEATHER_CHESTPLATE,"item/leather_chestplate"),
    (tex::TILE_LEATHER_LEGGINGS,"item/leather_leggings"),
    (tex::TILE_LEATHER_BOOTS,"item/leather_boots"),
    (tex::TILE_GOLDEN_HELMET,"item/golden_helmet"),
    (tex::TILE_GOLDEN_CHESTPLATE,"item/golden_chestplate"),
    (tex::TILE_GOLDEN_LEGGINGS,"item/golden_leggings"),
    (tex::TILE_GOLDEN_BOOTS,"item/golden_boots"),
    (tex::TILE_CHAINMAIL_HELMET,"item/chainmail_helmet"),
    (tex::TILE_CHAINMAIL_CHESTPLATE,"item/chainmail_chestplate"),
    (tex::TILE_CHAINMAIL_LEGGINGS,"item/chainmail_leggings"),
    (tex::TILE_CHAINMAIL_BOOTS,"item/chainmail_boots"),
    (tex::TILE_GOLDEN_SWORD,"item/golden_sword"),
    (tex::TILE_NETHERITE_PICKAXE,"item/netherite_pickaxe"),
    (tex::TILE_NETHERITE_AXE,"item/netherite_axe"),
    (tex::TILE_NETHERITE_SHOVEL,"item/netherite_shovel"),
    (tex::TILE_NETHERITE_SWORD,"item/netherite_sword"),
    (tex::TILE_NETHERITE_HOE,"item/netherite_hoe"),
    (tex::TILE_COPPER_BLOCK,"block/copper_block"),
    // Cobre completo (1208..=1245): nomes vanilla por estágio;
    (tex::TILE_COBRE_BLOCO_FIRST,"block/exposed_copper"),(tex::TILE_COBRE_BLOCO_FIRST+1,"block/weathered_copper"),(tex::TILE_COBRE_BLOCO_FIRST+2,"block/oxidized_copper"),
    (tex::TILE_COBRE_CORTADO_FIRST+0,"block/cut_copper"),
    (tex::TILE_COBRE_CORTADO_FIRST+1,"block/exposed_cut_copper"),
    (tex::TILE_COBRE_CORTADO_FIRST+2,"block/weathered_cut_copper"),
    (tex::TILE_COBRE_CORTADO_FIRST+3,"block/oxidized_cut_copper"),
    (tex::TILE_COBRE_GRADE_FIRST+0,"block/copper_grate"),
    (tex::TILE_COBRE_GRADE_FIRST+1,"block/exposed_copper_grate"),
    (tex::TILE_COBRE_GRADE_FIRST+2,"block/weathered_copper_grate"),
    (tex::TILE_COBRE_GRADE_FIRST+3,"block/oxidized_copper_grate"),
    (tex::TILE_COBRE_LAMPADA_FIRST+0,"block/copper_bulb"),
    (tex::TILE_COBRE_LAMPADA_FIRST+1,"block/exposed_copper_bulb"),
    (tex::TILE_COBRE_LAMPADA_FIRST+2,"block/weathered_copper_bulb"),
    (tex::TILE_COBRE_LAMPADA_FIRST+3,"block/oxidized_copper_bulb"),
    (tex::TILE_COBRE_LAMPADA_FIRST+4,"block/copper_bulb_lit"),
    (tex::TILE_COBRE_LAMPADA_FIRST+5,"block/exposed_copper_bulb_lit"),
    (tex::TILE_COBRE_LAMPADA_FIRST+6,"block/weathered_copper_bulb_lit"),
    (tex::TILE_COBRE_LAMPADA_FIRST+7,"block/oxidized_copper_bulb_lit"),
    (tex::TILE_COBRE_PORTA_FIRST+0,"block/copper_door_bottom"),
    (tex::TILE_COBRE_PORTA_FIRST+1,"block/exposed_copper_door_bottom"),
    (tex::TILE_COBRE_PORTA_FIRST+2,"block/weathered_copper_door_bottom"),
    (tex::TILE_COBRE_PORTA_FIRST+3,"block/oxidized_copper_door_bottom"),
    (tex::TILE_COBRE_PORTA_FIRST+4,"block/copper_door_top"),
    (tex::TILE_COBRE_PORTA_FIRST+5,"block/exposed_copper_door_top"),
    (tex::TILE_COBRE_PORTA_FIRST+6,"block/weathered_copper_door_top"),
    (tex::TILE_COBRE_PORTA_FIRST+7,"block/oxidized_copper_door_top"),
    (tex::TILE_COBRE_PORTA_ITEM_FIRST+0,"item/copper_door"),
    (tex::TILE_COBRE_PORTA_ITEM_FIRST+1,"item/exposed_copper_door"),
    (tex::TILE_COBRE_PORTA_ITEM_FIRST+2,"item/weathered_copper_door"),
    (tex::TILE_COBRE_PORTA_ITEM_FIRST+3,"item/oxidized_copper_door"),
    (tex::TILE_COBRE_ALCAPAO_FIRST+0,"block/copper_trapdoor"),
    (tex::TILE_COBRE_ALCAPAO_FIRST+1,"block/exposed_copper_trapdoor"),
    (tex::TILE_COBRE_ALCAPAO_FIRST+2,"block/weathered_copper_trapdoor"),
    (tex::TILE_COBRE_ALCAPAO_FIRST+3,"block/oxidized_copper_trapdoor"),
    (tex::TILE_COBRE_PARA_RAIOS,"block/lightning_rod"),(tex::TILE_COBRE_PARA_RAIOS_ON,"block/lightning_rod"),
    (tex::TILE_COBRE_BLOCO_BRUTO,"block/raw_copper_block"),
    (tex::TILE_DEEPSLATE_COBBLED,"block/cobbled_deepslate"),
    (tex::TILE_BREEZE_ROD,"item/breeze_rod"),
    (tex::TILE_CANDLE_COLORED_FIRST+0,"block/white_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+1,"block/orange_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+2,"block/magenta_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+3,"block/light_blue_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+4,"block/yellow_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+5,"block/lime_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+6,"block/pink_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+7,"block/gray_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+8,"block/light_gray_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+9,"block/cyan_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+10,"block/purple_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+11,"block/blue_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+12,"block/brown_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+13,"block/green_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+14,"block/red_candle"),
    (tex::TILE_CANDLE_COLORED_FIRST+15,"block/black_candle"),
    (tex::TILE_FLOWER_FIRST+0,"block/blue_orchid"),
    (tex::TILE_FLOWER_FIRST+1,"block/allium"),
    (tex::TILE_FLOWER_FIRST+2,"block/red_tulip"),
    (tex::TILE_FLOWER_FIRST+3,"block/orange_tulip"),
    (tex::TILE_FLOWER_FIRST+4,"block/white_tulip"),
    (tex::TILE_FLOWER_FIRST+5,"block/pink_tulip"),
    (tex::TILE_FLOWER_FIRST+6,"block/oxeye_daisy"),
    (tex::TILE_FLOWER_FIRST+7,"block/cornflower"),
    (tex::TILE_FLOWER_FIRST+8,"block/lily_of_the_valley"),
    (tex::TILE_FLOWER_FIRST+9,"block/wither_rose"),
    (tex::TILE_FLOWER_FIRST+10,"block/azure_bluet"),
    (tex::TILE_CAKE_CANDLE,"item/candle"),
    (tex::TILE_POWERED_RAIL_OFF, "block/powered_rail"),
    (tex::TILE_POWERED_RAIL_ON, "block/powered_rail_on"),
    (tex::TILE_DETECTOR_RAIL_OFF, "block/detector_rail"),
    (tex::TILE_DETECTOR_RAIL_ON, "block/detector_rail_on"),
    (tex::TILE_ACTIVATOR_RAIL_OFF, "block/activator_rail"),
    (tex::TILE_ACTIVATOR_RAIL_ON, "block/activator_rail_on"),
    (tex::TILE_BEETROOT_CROP_0, "block/beetroots_stage0"),
    (tex::TILE_BEETROOT_CROP_0 + 1, "block/beetroots_stage1"),
    (tex::TILE_BEETROOT_CROP_0 + 2, "block/beetroots_stage2"),
    (tex::TILE_BEETROOT_CROP_LAST, "block/beetroots_stage3"),
    (tex::TILE_BEETROOT_SEEDS, "item/beetroot_seeds"),
    (tex::TILE_BEETROOT_ITEM, "item/beetroot"),
    (tex::TILE_BEETROOT_SOUP, "item/beetroot_soup"),
    (tex::TILE_CAMPFIRE_LIT, "block/campfire_fire"),
    (tex::TILE_CAMPFIRE_UNLIT, "block/campfire_log"),
    (tex::TILE_SADDLE, "item/saddle"),
    (tex::TILE_LADDER, "block/ladder"),
    (tex::TILE_SMOOTH_STONE_SLAB_SIDE, "block/smooth_stone_slab_side"),
    (tex::TILE_SMOKER_FRONT, "block/smoker_front"),
    (tex::TILE_SMOKER_BOTTOM, "block/smoker_bottom"),
    (tex::TILE_OAK_DOOR_DROP, "item/oak_door"),
    (tex::TILE_FURNACE_LIT, "block/furnace_front_on"),
    (tex::TILE_SMOKER_LIT, "block/smoker_front_on"),
    (tex::TILE_COD_BUCKET, "item/cod_bucket"),
    (tex::TILE_SALMON_BUCKET,"item/salmon_bucket"),
    (tex::TILE_PUFFERFISH_BUCKET,"item/pufferfish_bucket"),
    (tex::TILE_TROPICAL_FISH_BUCKET,"item/tropical_fish_bucket"),
    (tex::TILE_TROPICAL_PATTERN_FIRST+0,"entity/fish/tropical_a_pattern_1"),
    (tex::TILE_TROPICAL_PATTERN_FIRST+1,"entity/fish/tropical_a_pattern_2"),
    (tex::TILE_TROPICAL_PATTERN_FIRST+2,"entity/fish/tropical_a_pattern_3"),
    (tex::TILE_TROPICAL_PATTERN_FIRST+3,"entity/fish/tropical_a_pattern_4"),
    (tex::TILE_TROPICAL_PATTERN_FIRST+4,"entity/fish/tropical_a_pattern_5"),
    (tex::TILE_TROPICAL_PATTERN_FIRST+5,"entity/fish/tropical_a_pattern_6"),
    (tex::TILE_TROPICAL_PATTERN_FIRST+6,"entity/fish/tropical_b_pattern_1"),
    (tex::TILE_TROPICAL_PATTERN_FIRST+7,"entity/fish/tropical_b_pattern_2"),
    (tex::TILE_TROPICAL_PATTERN_FIRST+8,"entity/fish/tropical_b_pattern_3"),
    (tex::TILE_TROPICAL_PATTERN_FIRST+9,"entity/fish/tropical_b_pattern_4"),
    (tex::TILE_TROPICAL_PATTERN_FIRST+10,"entity/fish/tropical_b_pattern_5"),
    (tex::TILE_TROPICAL_PATTERN_FIRST+11,"entity/fish/tropical_b_pattern_6"),

    (tex::TILE_SALMON, "item/salmon"),
    (tex::TILE_COOKED_SALMON, "item/cooked_salmon"),
    (tex::TILE_COOKED_COD, "item/cooked_cod"),
    (tex::TILE_RABBIT_HIDE, "item/rabbit_hide"),
    (tex::TILE_CARROT_ON_A_STICK, "item/carrot_on_a_stick"),
    (tex::TILE_PIG_SADDLE, "entity/pig/pig_saddle"),
    (tex::TILE_TROPICAL_FISH, "item/tropical_fish"),
    (tex::TILE_ITEM_FRAME, "item/item_frame"),
    (tex::TILE_ITEM_FRAME_BACK, "block/item_frame"),
    (tex::TILE_ITEM_FRAME_WOOD, "block/birch_planks"),
    (tex::TILE_INK_SAC,"item/ink_sac"),
    (tex::TILE_GLOW_INK_SAC,"item/glow_ink_sac"),
    (tex::TILE_GLOW_ITEM_FRAME,"item/glow_item_frame"),
    (tex::TILE_GLOW_FRAME_BACK,"block/glow_item_frame"),
    (tex::TILE_OAK_SIGN,"item/oak_sign"),
    (tex::TILE_HANGING_OAK_ITEM,"item/oak_hanging_sign"),
    (tex::TILE_ARMOR_STAND_ITEM,"item/armor_stand"),
    (tex::TILE_FLOWER_POT,"block/flower_pot"),
    (tex::TILE_FLOWER_POT_ITEM,"item/flower_pot"),
    (tex::TILE_CLAY,"block/clay"),
    (tex::TILE_CLAY_BALL,"item/clay_ball"),
    (tex::TILE_BRICK_ITEM,"item/brick"),
    (tex::TILE_BARREL_TOP,"block/barrel_top"),
    (tex::TILE_BARREL_SIDE,"block/barrel_side"),
    (tex::TILE_BARREL_BOTTOM,"block/barrel_bottom"),
    (tex::TILE_BARREL_OPEN,"block/barrel_top_open"),
    (tex::TILE_NOTE_BLOCK,"block/note_block"),
    (tex::TILE_BEE_NEST_TOP,"block/bee_nest_top"),
    (tex::TILE_BEE_NEST_SIDE,"block/bee_nest_side"),
    (tex::TILE_BEE_NEST_BOTTOM,"block/bee_nest_bottom"),
    (tex::TILE_BEE_NEST_FRONT,"block/bee_nest_front"),
    (tex::TILE_BEE_NEST_FULL,"block/bee_nest_front_honey"),
    (tex::TILE_BEEHIVE_END,"block/beehive_end"),
    (tex::TILE_BEEHIVE_SIDE,"block/beehive_side"),
    (tex::TILE_BEEHIVE_FRONT,"block/beehive_front"),
    (tex::TILE_BEEHIVE_FULL,"block/beehive_front_honey"),
    (tex::TILE_HONEYCOMB,"item/honeycomb"),
    (tex::TILE_BETULA_LOG_SIDE,"block/birch_log"),(tex::TILE_BETULA_LOG_TOP,"block/birch_log_top"),
    (tex::TILE_BETULA_LEAVES,"block/birch_leaves"),(tex::TILE_BETULA_PLANKS,"block/birch_planks"),
    (tex::TILE_BETULA_SAPLING,"block/birch_sapling"),
    (tex::TILE_HONEY_BOTTLE,"item/honey_bottle"),
    (tex::TILE_HONEYCOMB_BLOCK,"block/honeycomb_block"),
    (tex::TILE_PAINTING_ITEM,"item/painting"),
    (tex::TILE_HONEY_BLOCK_TOP,"block/honey_block_top"),
    (tex::TILE_HONEY_BLOCK_SIDE,"block/honey_block_side"),
    (tex::TILE_HONEY_BLOCK_BOTTOM,"block/honey_block_bottom"),
    (tex::TILE_CHAIN_BLOCK,"block/chain"),
    (tex::TILE_CHAIN_ITEM,"item/chain"),
    (tex::TILE_STRIPPED_OAK_SIDE,"block/stripped_oak_log"),
    (tex::TILE_STRIPPED_OAK_TOP,"block/stripped_oak_log_top"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_SIDE,"block/jukebox_side"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_TOP,"block/jukebox_top"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+0,"item/music_disc_13"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+1,"item/music_disc_cat"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+2,"item/music_disc_blocks"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+3,"item/music_disc_chirp"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+4,"item/music_disc_far"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+5,"item/music_disc_mall"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+6,"item/music_disc_mellohi"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+7,"item/music_disc_stal"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+8,"item/music_disc_strad"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+9,"item/music_disc_ward"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+10,"item/music_disc_11"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+11,"item/music_disc_wait"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+12,"item/music_disc_pigstep"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+13,"item/music_disc_otherside"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+14,"item/music_disc_5"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+15,"item/music_disc_relic"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+16,"item/music_disc_creator"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+17,"item/music_disc_creator_music_box"),
    #[cfg(feature="experimental-jukebox")]
    (tex::TILE_JUKEBOX_DISC_FIRST+18,"item/music_disc_precipice"),
    (tex::TILE_DARK_OAK_LOG_TOP, "block/dark_oak_log_top"),
    (tex::TILE_PUMPKIN_SIDE, "block/pumpkin_side"),
    (tex::TILE_PUMPKIN_TOP, "block/pumpkin_top"),
    (tex::TILE_CARVED_PUMPKIN_FACE, "block/carved_pumpkin"),
    (tex::TILE_JACK_FACE, "block/jack_o_lantern"),
    (tex::TILE_PUMPKIN_SEEDS, "item/pumpkin_seeds"),
];

/// Tile nosso para um caminho de textura referenciado por um model
/// JSON (`block/oak_planks`, sem namespace nem `.png`), para o bake
/// de modelos de bloco (`vanilla_model.rs`). Primeiro o casamento
/// exato com `TILE_SPECS` (a primeira spec que lista o caminho —
/// `block/dirt` é o tile de terra, não o lado da terra arada);
/// depois apelidos de texturas próximas que não têm tile próprio.
/// `None` = sem equivalente: o bloco inteiro cai no fallback de
/// geometria própria (nunca textura errada silenciosa).
pub fn tile_for_texture_path(path: &str) -> Option<u16> {
    #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
    if crate::stonecutter_station_qa::active(){if let Some((id,_))=crate::stonecutter_station_qa::TILES.into_iter().find(|(_,name)|*name==path){return Some(id);}}
    #[cfg(feature="qa-stonecutter-native")]
    if let Some((id,_))=crate::stonecutter_native::TILES.into_iter().find(|(_,name)|*name==path){return Some(id);}
    #[cfg(feature="qa-hay-native")]
    if path=="block/hay_block_top"{return Some(crate::hay_native::TOP);}
    #[cfg(feature="qa-mycelium-native")]
    if let Some((tile,_))=crate::mycelium_native::TILES.into_iter().find(|(_,name)|*name==path){return Some(tile);}
    for spec in TILE_SPECS {
        if spec.tile==tex::TILE_REDSTONE_BLOCK&&!crate::block::qa_redstone_block_enabled(){continue;}
        if spec.paths.contains(&path) {
            return Some(spec.tile);
        }
    }
    if let Some(&(tile, _)) = EXTRA_EXACT_TILES.iter().find(|&&(_, name)| name == path) {
        return Some(tile);
    }
    let alias = match path {
        // Estágios intermediários de cultura: o tile do estágio
        // nosso mais próximo (a idade exata já é escolhida no mapa
        // de estados; isto cobre pacote/modelo de outra versão).
        "block/wheat_stage1" => tex::TILE_WHEAT_0,
        "block/wheat_stage3" | "block/wheat_stage4" => tex::TILE_WHEAT_1,
        "block/wheat_stage6" => tex::TILE_WHEAT_2,
        "block/nether_wart_stage2" => tex::TILE_NETHER_WART_3,
        "block/melon_stem" => tex::TILE_MELON_STEM_3,
        "block/attached_melon_stem" => tex::TILE_MELON_STEM_3,
        "block/redstone_dust_line1" => tex::TILE_REDSTONE_DUST_LINE,
        "block/end_stone" => tex::TILE_VOID_STONE,
        "block/stone_pressure_plate" => tex::TILE_PRESSURE_PLATE,
        "block/dark_oak_leaves" => tex::TILE_DARK_OAK_LEAVES,
        "block/grass" => tex::TILE_TALL_GRASS,
        _ => return None,
    };
    Some(alias)
}

/// Cores de líquido das poções, na ordem de `alchemy::POTION_KINDS`
/// (água, estranha, cura, dano, regeneração, força, velocidade,
/// resistência ao fogo, visão noturna, respiração aquática,
/// fraqueza, veneno, lentidão, salto) — tiles
/// `TILE_POTION_BASE..+14` e `TILE_SPLASH_POTION_BASE..+14`.
const POTION_TINTS: [[u8; 3]; 14] = [
    [0x38, 0x5d, 0xc6],
    [0x00, 0x00, 0xff],
    [0xf8, 0x24, 0x23],
    [0x43, 0x0a, 0x09],
    [0xcd, 0x5c, 0xab],
    [0x93, 0x24, 0x23],
    [0x7c, 0xaf, 0xc6],
    [0xe4, 0x9a, 0x3a],
    [0x1f, 0x1f, 0xa1],
    [0x2e, 0x52, 0x99],
    [0x48, 0x4d, 0x48],
    [0x4e, 0x93, 0x31],
    [0x5a, 0x6c, 0x81],
    [0x22, 0xff, 0x4c],
];

/// Ícone de slot a partir do pacote, chaveado pelo nome PT interno
/// do item (`ItemDef::name`). Item sem entrada aqui (tech/cinética/
/// armazenamento) mantém o ícone procedural redesenhado. Bloco com
/// `iso_top` vira miniatura isométrica de cubo (topo + duas faces,
/// como no vanilla) composta na abertura a partir dos tiles reais
/// — antes era a face lateral plana, e a diferença de qualidade
/// para os itens vanilla na mesma grade era gritante (foto do
/// David, 2026-12-12).
#[derive(Clone, Copy, Debug)]
pub struct ItemIconSpec {
    pub name: &'static str,
    pub paths: &'static [&'static str],
    pub tint: Option<[u8; 3]>,
    pub overlay: Option<&'static str>,
    pub crop: Option<[f32; 4]>,
    /// Textura do topo para ícone isométrico de bloco (a base do
    /// spec é a lateral). `None` = ícone plano (item de verdade).
    pub iso_top: Option<&'static str>,
    /// Forma do ícone iso: 1,0 cubo, 0,5 laje, -1 escada.
    pub iso_height: f32,
}

macro_rules! i {
    ($name:expr, $path:expr) => {
        ItemIconSpec { name: $name, paths: &[$path], tint: None, overlay: None, crop: None, iso_top: None, iso_height: 1.0 }
    };
}
macro_rules! it {
    ($name:expr, $path:expr, $tint:expr) => {
        ItemIconSpec { name: $name, paths: &[$path], tint: Some($tint), overlay: None, crop: None, iso_top: None, iso_height: 1.0 }
    };
}
macro_rules! io {
    ($name:expr, $path:expr, $overlay:expr, $tint:expr) => {
        ItemIconSpec { name: $name, paths: &[$path], tint: Some($tint), overlay: Some($overlay), crop: None, iso_top: None, iso_height: 1.0 }
    };
}
/// Bloco isométrico: lateral + topo.
macro_rules! ib {
    ($name:expr, $side:expr, $top:expr) => {
        ItemIconSpec { name: $name, paths: &[$side], tint: None, overlay: None, crop: None, iso_top: Some($top), iso_height: 1.0 }
    };
}
/// Bloco isométrico com tingimento (folhas/grama).
macro_rules! ibt {
    ($name:expr, $side:expr, $top:expr, $tint:expr) => {
        ItemIconSpec { name: $name, paths: &[$side], tint: Some($tint), overlay: None, crop: None, iso_top: Some($top), iso_height: 1.0 }
    };
}
/// Laje/escada isométrica (altura 0,5 ou -1 = escada).
macro_rules! ibh {
    ($name:expr, $side:expr, $top:expr, $height:expr) => {
        ItemIconSpec { name: $name, paths: &[$side], tint: None, overlay: None, crop: None, iso_top: Some($top), iso_height: $height }
    };
}

pub const ITEM_ICON_SPECS: &[ItemIconSpec] = &[
    #[cfg(feature="experimental-jukebox")]
    ib!("toca-discos","block/jukebox_side","block/jukebox_top"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco 13","item/music_disc_13"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco cat","item/music_disc_cat"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco blocks","item/music_disc_blocks"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco chirp","item/music_disc_chirp"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco far","item/music_disc_far"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco mall","item/music_disc_mall"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco mellohi","item/music_disc_mellohi"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco stal","item/music_disc_stal"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco strad","item/music_disc_strad"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco ward","item/music_disc_ward"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco 11","item/music_disc_11"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco wait","item/music_disc_wait"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco pigstep","item/music_disc_pigstep"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco otherside","item/music_disc_otherside"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco 5","item/music_disc_5"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco relic","item/music_disc_relic"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco creator","item/music_disc_creator"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco creator music box","item/music_disc_creator_music_box"),
    #[cfg(feature="experimental-jukebox")]
    i!("disco precipice","item/music_disc_precipice"),
    i!("escama de tatu","item/armadillo_scute"),i!("pincel","item/brush"),i!("armadura de lobo","item/wolf_armor"),i!("escama de tartaruga","item/scute"),i!("capacete de tartaruga","item/turtle_helmet"),i!("ovo de tartaruga","block/turtle_egg"),i!("alga marinha","block/seagrass"),
    i!("corante branco", "item/white_dye"),
    i!("corante laranja", "item/orange_dye"),
    i!("corante magenta", "item/magenta_dye"),
    i!("corante azul-claro", "item/light_blue_dye"),
    i!("corante amarelo", "item/yellow_dye"),
    i!("corante verde-limao", "item/lime_dye"),
    i!("corante rosa", "item/pink_dye"),
    i!("corante cinza", "item/gray_dye"),
    i!("corante cinza-claro", "item/light_gray_dye"),
    i!("corante ciano", "item/cyan_dye"),
    i!("corante roxo", "item/purple_dye"),
    i!("corante azul", "item/blue_dye"),
    i!("corante marrom", "item/brown_dye"),
    i!("corante verde", "item/green_dye"),
    i!("corante vermelho", "item/red_dye"),
    i!("corante preto", "item/black_dye"),
    i!("dente-de-leao", "block/dandelion"),
    ib!("bloco musical", "block/note_block", "block/note_block"),
    i!("graos de cacau", "item/cocoa_beans"),
    i!("biscoito", "item/cookie"),
    i!("bagas doces","item/sweet_berries"),
    i!("bagas luminosas","item/glow_berries"),
    i!("fragmento de ametista","item/amethyst_shard"),
    i!("luneta","item/spyglass"),
    ib!("basalto liso","block/smooth_basalt","block/smooth_basalt"),
    ib!("calcita","block/calcite","block/calcite"),
    ib!("bloco de ametista","block/amethyst_block","block/amethyst_block"),
    ib!("vidro fume","block/tinted_glass","block/tinted_glass"),
    ib!("bloco de gotejamento","block/dripstone_block","block/dripstone_block"),
    i!("gotejamento pontiagudo","item/pointed_dripstone"),
    ib!("bloco de musgo","block/moss_block","block/moss_block"),
    ib!("tapete de musgo","block/moss_block","block/moss_block"),
    ib!("terra enraizada","block/rooted_dirt","block/rooted_dirt"),
    i!("raizes pendentes","block/hanging_roots"),
    i!("azaleia","block/azalea_top"),
    i!("azaleia florida","block/flowering_azalea_top"),
    ib!("folhas de azaleia","block/azalea_leaves","block/azalea_leaves"),
    ib!("folhas de azaleia florida","block/flowering_azalea_leaves","block/flowering_azalea_leaves"),
    i!("folha grande","block/big_dripleaf_top"),
    i!("folha pequena","block/small_dripleaf_top"),
    i!("flor de esporos","block/spore_blossom"),
    i!("aglomerado de ametista","block/amethyst_cluster"),
    ib!("pedra negra","block/blackstone","block/blackstone"),
    ib!("pedra negra polida","block/polished_blackstone","block/polished_blackstone"),
    ib!("tijolos de pedra negra polida","block/polished_blackstone_bricks","block/polished_blackstone_bricks"),
    ib!("tijolos lascados de pedra negra polida","block/cracked_polished_blackstone_bricks","block/cracked_polished_blackstone_bricks"),
    ib!("pedra negra polida entalhada","block/chiseled_polished_blackstone","block/chiseled_polished_blackstone"),
    ib!("basalto","block/basalt_side","block/basalt_side"),
    ib!("pedra negra dourada","block/gilded_blackstone","block/gilded_blackstone"),
    i!("lanterna de alma","item/soul_lantern"),
    // Ferramentas e armadura.
    i!("picareta de madeira", "item/wooden_pickaxe"),
    i!("machado de madeira", "item/wooden_axe"),
    i!("pa de madeira", "item/wooden_shovel"),
    i!("espada de madeira", "item/wooden_sword"),
    i!("enxada de madeira", "item/wooden_hoe"),
    i!("picareta de pedra", "item/stone_pickaxe"),
    i!("machado de pedra", "item/stone_axe"),
    i!("pa de pedra", "item/stone_shovel"),
    i!("espada de pedra", "item/stone_sword"),
    i!("enxada de pedra", "item/stone_hoe"),
    i!("picareta de ferro", "item/iron_pickaxe"),
    i!("machado de ferro", "item/iron_axe"),
    i!("pa de ferro", "item/iron_shovel"),
    i!("espada de ferro", "item/iron_sword"),
    i!("enxada de ferro", "item/iron_hoe"),
    i!("picareta de diamante", "item/diamond_pickaxe"),
    i!("machado de diamante", "item/diamond_axe"),
    i!("pa de diamante", "item/diamond_shovel"),
    i!("espada de diamante", "item/diamond_sword"),
    i!("enxada de diamante", "item/diamond_hoe"),
    i!("capacete de ferro", "item/iron_helmet"),
    i!("peitoral de ferro", "item/iron_chestplate"),
    i!("calca de ferro", "item/iron_leggings"),
    i!("botas de ferro", "item/iron_boots"),
    i!("capuz de couro", "item/leather_helmet"),
    i!("tunica de couro", "item/leather_chestplate"),
    i!("calca de couro", "item/leather_leggings"),
    i!("botas de couro", "item/leather_boots"),
    i!("capacete de ouro", "item/golden_helmet"),
    i!("peitoral de ouro", "item/golden_chestplate"),
    i!("calca de ouro", "item/golden_leggings"),
    i!("botas de ouro", "item/golden_boots"),
    i!("capacete de malha", "item/chainmail_helmet"),
    i!("peitoral de malha", "item/chainmail_chestplate"),
    i!("calca de malha", "item/chainmail_leggings"),
    i!("botas de malha", "item/chainmail_boots"),
    i!("espada de ouro", "item/golden_sword"),
    i!("capacete de diamante", "item/diamond_helmet"),
    i!("peitoral de diamante", "item/diamond_chestplate"),
    i!("calca de diamante", "item/diamond_leggings"),
    i!("botas de diamante", "item/diamond_boots"),
    i!("capacete de netherita", "item/netherite_helmet"),
    i!("peitoral de netherita", "item/netherite_chestplate"),
    i!("calca de netherita", "item/netherite_leggings"),
    i!("botas de netherita", "item/netherite_boots"),
    i!("picareta de netherita", "item/netherite_pickaxe"),
    i!("machado de netherita", "item/netherite_axe"),
    i!("pa de netherita", "item/netherite_shovel"),
    i!("espada de netherita", "item/netherite_sword"),
    i!("enxada de netherita", "item/netherite_hoe"),
    i!("mesa de ferraria", "block/smithing_table_front"),
    i!("detritos antigos", "block/ancient_debris_side"),
    i!("fragmento de netherita", "item/netherite_scrap"),
    i!("lingote de netherita", "item/netherite_ingot"),
    i!("bloco de cobre", "block/copper_block"),
    i!("pedra profunda lascada", "block/cobbled_deepslate"),
    i!("vara de brisa", "item/breeze_rod"),
    i!("molde de melhoria de netherita", "item/netherite_upgrade_smithing_template"),
    i!("molde de enfeite costa", "item/coast_armor_trim_smithing_template"),
    i!("molde de enfeite dunas", "item/dune_armor_trim_smithing_template"),
    i!("molde de enfeite olho", "item/eye_armor_trim_smithing_template"),
    i!("molde de enfeite silencio", "item/silence_armor_trim_smithing_template"),
    i!("molde de enfeite mare", "item/tide_armor_trim_smithing_template"),
    i!("molde de enfeite vex", "item/vex_armor_trim_smithing_template"),
    i!("molde de enfeite corado", "item/ward_armor_trim_smithing_template"),
    i!("molde de enfeite selvagem", "item/wild_armor_trim_smithing_template"),
    i!("molde de enfeite costela", "item/rib_armor_trim_smithing_template"),
    i!("molde de enfeite sentinela", "item/sentry_armor_trim_smithing_template"),
    i!("molde de enfeite espiga", "item/spire_armor_trim_smithing_template"),
    i!("molde de enfeite fluxo", "item/flow_armor_trim_smithing_template"),
    i!("molde de enfeite parafuso", "item/bolt_armor_trim_smithing_template"),
    i!("molde de enfeite focinho", "item/snout_armor_trim_smithing_template"),
    i!("molde de enfeite desbravador", "item/wayfinder_armor_trim_smithing_template"),
    i!("molde de enfeite criador", "item/raiser_armor_trim_smithing_template"),
    i!("molde de enfeite moldador", "item/shaper_armor_trim_smithing_template"),
    i!("molde de enfeite anfitriao", "item/host_armor_trim_smithing_template"),
    // Comidas.
    i!("maca", "item/apple"),
    i!("maca dourada", "item/golden_apple"),
    ItemIconSpec { name:"maca dourada encantada",paths:&["item/enchanted_golden_apple","item/golden_apple"],
        tint:None,overlay:None,crop:None,iso_top:None,iso_height:1.0 },
    i!("pao", "item/bread"),
    i!("porco cru", "item/porkchop"),
    i!("porco assado", "item/cooked_porkchop"),
    i!("carne podre", "item/rotten_flesh"),
    i!("frango cru", "item/chicken"),
    i!("frango assado", "item/cooked_chicken"),
    i!("pena", "item/feather"),
    i!("bolo", "item/cake"),
    i!("ovo", "item/egg"),
    i!("flecha", "item/arrow"),
    i!("farinha de osso", "item/bone_meal"),
    i!("arco", "item/bow"),
    i!("batata", "item/potato"),
    i!("batata assada", "item/baked_potato"),
    i!("cogumelo marrom", "block/brown_mushroom"),
    i!("cogumelo vermelho", "block/red_mushroom"),
    i!("tigela", "item/bowl"),
    i!("ensopado de cogumelos", "item/mushroom_stew"),
    i!("beterraba","item/beetroot"),
    i!("sopa de beterraba","item/beetroot_soup"),
    i!("sementes de beterraba","item/beetroot_seeds"),
    i!("ensopado de coelho","item/rabbit_stew"),
    i!("torta de abobora","item/pumpkin_pie"),
    i!("batata venenosa","item/poisonous_potato"),
    i!("carne bovina crua", "item/beef"),
    i!("bife", "item/cooked_beef"),
    i!("balde de leite", "item/milk_bucket"),
    i!("carneiro cru", "item/mutton"),
    i!("carneiro assado", "item/cooked_mutton"),
    i!("cenoura", "item/carrot"),
    i!("cenoura dourada", "item/golden_carrot"),
    i!("fatia de melancia", "item/melon_slice"),
    i!("fatia de melancia reluzente", "item/glistering_melon_slice"),
    i!("coelho cru", "item/rabbit"),
    i!("coelho assado", "item/cooked_rabbit"),
    i!("baiacu", "item/pufferfish"),
    i!("fruta do coro", "item/chorus_fruit"),
    i!("fruta do coro estourada", "item/popped_chorus_fruit"),
    // Materiais e ingredientes.
    i!("graveto", "item/stick"),
    i!("carvao", "item/coal"),
    i!("carvao vegetal", "item/charcoal"),
    i!("cobre bruto", "item/raw_copper"),
    i!("ferro bruto", "item/raw_iron"),
    i!("ouro bruto", "item/raw_gold"),
    i!("barra de cobre", "item/copper_ingot"),
    i!("barra de ferro", "item/iron_ingot"),
    i!("barra de ouro", "item/gold_ingot"),
    i!("pepita de ouro", "item/gold_nugget"),
    i!("diamante", "item/diamond"),
    i!("esmeralda", "item/emerald"),
    i!("po de redstone", "item/redstone"),
    i!("lapis-lazuli", "item/lapis_lazuli"),
    i!("silex", "item/flint"),
    i!("trigo", "item/wheat"),
    i!("sementes", "item/wheat_seeds"),
    i!("sementes de melancia", "item/melon_seeds"),
    i!("couro", "item/leather"),
    i!("papel", "item/paper"),
    i!("livro", "item/book"),
    i!("livro encantado", "item/enchanted_book"),
    i!("acucar", "item/sugar"),
    i!("polvora", "item/gunpowder"),
    i!("linha", "item/string"),
    i!("tesoura", "item/shears"),
    i!("vara de pesca", "item/fishing_rod"),
    i!("cenoura no graveto", "item/carrot_on_a_stick"),
    i!("bacalhau cru", "item/cod"),
    i!("bacalhau assado", "item/cooked_cod"),
    i!("salmão cru", "item/salmon"),
    i!("balde de salmão","item/salmon_bucket"),
    i!("balde de baiacu","item/pufferfish_bucket"),
    i!("balde de peixe tropical","item/tropical_fish_bucket"),
    i!("balde de axolote","item/axolotl_bucket"),
    i!("chifre de cabra","item/goat_horn"),
    i!("salmão assado", "item/cooked_salmon"),
    i!("peixe tropical", "item/tropical_fish"),
    i!("osso", "item/bone"),
    i!("quartzo", "item/quartz"),
    i!("po luminoso", "item/glowstone_dust"),
    i!("vara de blaze", "item/blaze_rod"),
    i!("po de blaze", "item/blaze_powder"),
    i!("armadura de couro para cavalo", "item/leather_horse_armor"),
    i!("armadura de ferro para cavalo", "item/iron_horse_armor"),
    i!("armadura de ouro para cavalo", "item/golden_horse_armor"),
    i!("armadura de diamante para cavalo", "item/diamond_horse_armor"),
    i!("casco de shulker", "item/shulker_shell"),
    i!("perola do vazio", "item/ender_pearl"),
    i!("olho do vazio", "item/ender_eye"),
    i!("lagrima de ghast", "item/ghast_tear"),
    i!("olho de aranha", "item/spider_eye"),
    i!("olho de aranha fermentado", "item/fermented_spider_eye"),
    i!("creme de magma", "item/magma_cream"),
    i!("bola de slime","item/slime_ball"),
    i!("pe de coelho", "item/rabbit_foot"),
    i!("pele de coelho", "item/rabbit_hide"),
    i!("verruga infernal", "item/nether_wart"),
    i!("isqueiro", "item/flint_and_steel"),
    i!("balde", "item/bucket"),
    i!("balde de agua", "item/water_bucket"),
    i!("balde de lava", "item/lava_bucket"),
    i!("garrafa de vidro", "item/glass_bottle"),
    io!("garrafa com agua", "item/potion", "item/potion_overlay", [0x38, 0x5d, 0xc6]),
    io!("garrafa arremessavel com agua", "item/splash_potion", "item/potion_overlay", [0x38, 0x5d, 0xc6]),
    i!("bola de neve", "item/snowball"),
    i!("elitros", "item/elytra"),
    i!("membrana de phantom", "item/phantom_membrane"),
    i!("moldura de item", "item/item_frame"),
    i!("bolsa de tinta","item/ink_sac"),
    i!("bolsa de tinta brilhante","item/glow_ink_sac"),
    i!("moldura brilhante","item/glow_item_frame"),
    i!("placa de carvalho","item/oak_sign"),
    i!("placa suspensa de carvalho","item/oak_hanging_sign"),
    i!("suporte de armadura","item/armor_stand"),
    i!("vaso de flor","item/flower_pot"),
    i!("bola de argila","item/clay_ball"),
    i!("tijolo","item/brick"),
    i!("favo de mel","item/honeycomb"),
    i!("garrafa de mel","item/honey_bottle"),
    i!("quadro","item/painting"),
    i!("corrente de ferro","item/chain"),
    i!("foguete de papel", "item/firework_rocket"),
    i!("estrela do vazio", "item/nether_star"),
    ItemIconSpec {
        name: "cranio de wither",
        paths: &["entity/skeleton/wither_skeleton"],
        tint: None,
        overlay: None,
        crop: Some(FACE_64X32),
        iso_top: None,
        iso_height: 1.0,
    },
    i!("cristal do vazio", "item/end_crystal"),
    // Poções (base + overlay tingido, como no vanilla).
    io!("pocao estranha", "item/potion", "item/potion_overlay", [0x00, 0x00, 0xff]),
    io!("pocao de cura", "item/potion", "item/potion_overlay", [0xf8, 0x24, 0x23]),
    io!("pocao de dano", "item/potion", "item/potion_overlay", [0x43, 0x0a, 0x09]),
    io!("pocao de regeneracao", "item/potion", "item/potion_overlay", [0xcd, 0x5c, 0xab]),
    io!("pocao de forca", "item/potion", "item/potion_overlay", [0x93, 0x24, 0x23]),
    io!("pocao de velocidade", "item/potion", "item/potion_overlay", [0x7c, 0xaf, 0xc6]),
    io!("pocao de resistencia ao fogo", "item/potion", "item/potion_overlay", [0xe4, 0x9a, 0x3a]),
    io!("pocao de visao noturna", "item/potion", "item/potion_overlay", [0x1f, 0x1f, 0xa1]),
    io!("pocao de respiracao aquatica", "item/potion", "item/potion_overlay", [0x2e, 0x52, 0x99]),
    io!("pocao de fraqueza", "item/potion", "item/potion_overlay", [0x48, 0x4d, 0x48]),
    io!("pocao de veneno", "item/potion", "item/potion_overlay", [0x4e, 0x93, 0x31]),
    io!("pocao de lentidao", "item/potion", "item/potion_overlay", [0x5a, 0x6c, 0x81]),
    io!("pocao de salto", "item/potion", "item/potion_overlay", [0x22, 0xff, 0x4c]),
    io!("pocao arremessavel estranha", "item/splash_potion", "item/potion_overlay", [0x00, 0x00, 0xff]),
    io!("pocao arremessavel de cura", "item/splash_potion", "item/potion_overlay", [0xf8, 0x24, 0x23]),
    io!("pocao arremessavel de dano", "item/splash_potion", "item/potion_overlay", [0x43, 0x0a, 0x09]),
    io!("pocao arremessavel de regeneracao", "item/splash_potion", "item/potion_overlay", [0xcd, 0x5c, 0xab]),
    io!("pocao arremessavel de forca", "item/splash_potion", "item/potion_overlay", [0x93, 0x24, 0x23]),
    io!("pocao arremessavel de velocidade", "item/splash_potion", "item/potion_overlay", [0x7c, 0xaf, 0xc6]),
    io!("pocao arremessavel de resistencia ao fogo", "item/splash_potion", "item/potion_overlay", [0xe4, 0x9a, 0x3a]),
    io!("pocao arremessavel de visao noturna", "item/splash_potion", "item/potion_overlay", [0x1f, 0x1f, 0xa1]),
    io!("pocao arremessavel de respiracao aquatica", "item/splash_potion", "item/potion_overlay", [0x2e, 0x52, 0x99]),
    io!("pocao arremessavel de fraqueza", "item/splash_potion", "item/potion_overlay", [0x48, 0x4d, 0x48]),
    io!("pocao arremessavel de veneno", "item/splash_potion", "item/potion_overlay", [0x4e, 0x93, 0x31]),
    io!("pocao arremessavel de lentidao", "item/splash_potion", "item/potion_overlay", [0x5a, 0x6c, 0x81]),
    io!("pocao arremessavel de salto", "item/splash_potion", "item/potion_overlay", [0x22, 0xff, 0x4c]),
    // Itens de bloco (textura plana da face representativa).
    ItemIconSpec { name: "bloco de grama", paths: &["block/grass_block_side"], tint: Some(TINT_GRASS), overlay: Some("block/grass_block_side_overlay"), crop: None, iso_top: Some("block/grass_block_top"), iso_height: 1.0 },
    ib!("terra", "block/dirt", "block/dirt"),
    ib!("pedra", "block/stone", "block/stone"),
    ib!("areia", "block/sand", "block/sand"),
    ib!("tronco", "block/oak_log", "block/oak_log_top"),
    ibt!("folhas", "block/oak_leaves", "block/oak_leaves", TINT_FOLIAGE),
    ib!("tabuas", "block/oak_planks", "block/oak_planks"),
    ib!("vidro", "block/glass", "block/glass"),
    ib!("pedregulho", "block/cobblestone", "block/cobblestone"),
    ib!("pedregulho musgoso", "block/mossy_cobblestone", "block/mossy_cobblestone"),
    ib!("ardosia profunda", "block/deepslate", "block/deepslate_top"),
    ib!("cascalho", "block/gravel", "block/gravel"),
    i!("tocha", "block/torch"),
    ib!("bancada de trabalho", "block/crafting_table_front", "block/crafting_table_top"),
    ib!("fornalha", "block/furnace_front", "block/furnace_top"),
    ib!("pedra lisa", "block/smooth_stone", "block/smooth_stone"),
    ib!("la", "block/white_wool", "block/white_wool"),
    i!("cama", "item/red_bed"),
    i!("porta de madeira", "item/oak_door"),
    ibh!("laje de madeira", "block/oak_planks", "block/oak_planks", 0.5),
    ibh!("laje de pedra", "block/smooth_stone", "block/smooth_stone", 0.5),
    ibh!("escada de madeira", "block/oak_planks", "block/oak_planks", 0.5),
    ibh!("escada de pedra", "block/cobblestone", "block/cobblestone", 0.5),
    ib!("minerio de carvao", "block/coal_ore", "block/coal_ore"),
    ib!("minerio de cobre", "block/copper_ore", "block/copper_ore"),
    ib!("minerio de ferro", "block/iron_ore", "block/iron_ore"),
    ib!("minerio de ouro", "block/gold_ore", "block/gold_ore"),
    ib!("minerio de lapis", "block/lapis_ore", "block/lapis_ore"),
    ib!("minerio de redstone", "block/redstone_ore", "block/redstone_ore"),
    ib!("minerio de diamante", "block/diamond_ore", "block/diamond_ore"),
    ib!("minerio de quartzo", "block/nether_quartz_ore", "block/nether_quartz_ore"),
    ib!("rocha infernal", "block/netherrack", "block/netherrack"),
    ib!("pedra luminosa", "block/glowstone", "block/glowstone"),
    ib!("areia de almas", "block/soul_sand", "block/soul_sand"),
    ib!("magma", "block/magma", "block/magma"),
    ib!("tronco carmesim", "block/crimson_stem", "block/crimson_stem_top"),
    ib!("folhas carmesim", "block/nether_wart_block", "block/nether_wart_block"),
    i!("fungo infernal", "block/crimson_fungus"),
    ib!("bloco de quartzo", "block/quartz_block_side", "block/quartz_block_top"),
    ib!("estante de livros", "block/bookshelf", "block/oak_planks"),
    ib!("mesa de encantamento", "block/enchanting_table_side", "block/enchanting_table_top"),
    i!("bigorna", "block/anvil"),
    ib!("obsidiana", "block/obsidian", "block/obsidian"),
    i!("cana-de-acucar", "block/sugar_cane"),
    #[cfg(feature="qa-vine-native")]
    ItemIconSpec{name:"trepadeira",paths:&["item/vine","block/vine"],tint:Some(TINT_FOLIAGE),overlay:None,crop:None,iso_top:None,iso_height:1.0},
    #[cfg(feature="qa-lily-pad")]
    ItemIconSpec{name:"nenufar",paths:&["item/lily_pad","block/lily_pad"],tint:None,overlay:None,crop:None,iso_top:None,iso_height:1.0},
    ib!("bloco de ferro", "block/iron_block", "block/iron_block"),
    ib!("bloco de ouro", "block/gold_block", "block/gold_block"),
    ib!("bloco de diamante", "block/diamond_block", "block/diamond_block"),
    ib!("bloco de esmeralda", "block/emerald_block", "block/emerald_block"),
    #[cfg(feature="qa-redstone-block")]
    ib!("bloco de redstone", "block/redstone_block", "block/redstone_block"),
    ib!("tijolos de pedra", "block/stone_bricks", "block/stone_bricks"),
    ib!("pedra do vazio", "block/end_stone", "block/end_stone"),
    ib!("tijolos infernais", "block/nether_bricks", "block/nether_bricks"),
    ib!("caule do coro", "block/chorus_plant", "block/chorus_plant"),
    i!("ovo do dragao do vazio", "block/dragon_egg"),
    ib!("gerador de blaze", "block/spawner", "block/spawner"),
    ib!("moldura do portal final", "block/end_portal_frame_side", "block/end_portal_frame_top"),
    ib!("bloco de neve", "block/snow", "block/snow"),
    ib!("gelo", "block/ice", "block/ice"),
    ib!("cacto", "block/cactus_side", "block/cactus_top"),
    i!("arbusto seco", "block/dead_bush"),
    ib!("tronco de pinheiro", "block/spruce_log", "block/spruce_log_top"),
    ibt!("folhas de pinheiro", "block/spruce_leaves", "block/spruce_leaves", TINT_SPRUCE),
    ib!("tronco de carvalho escuro", "block/dark_oak_log", "block/dark_oak_log_top"),
    ibt!("folhas de carvalho escuro", "block/dark_oak_leaves", "block/dark_oak_leaves", TINT_FOLIAGE),
    ib!("tronco de carvalho palido", "block/pale_oak_log", "block/pale_oak_log_top"),
    ib!("folhas de carvalho palido", "block/pale_oak_leaves", "block/pale_oak_leaves"),
    ib!("tabuas de carvalho palido", "block/pale_oak_planks", "block/pale_oak_planks"),
    ib!("bloco de musgo palido", "block/pale_moss_block", "block/pale_moss_block"),
    ib!("coracao de creaking", "block/creaking_heart", "block/creaking_heart"),
    ib!("tronco de carvalho palido descascado", "block/stripped_pale_oak_log", "block/stripped_pale_oak_log_top"),
    ib!("lenha de carvalho palido", "block/pale_oak_log", "block/pale_oak_log"),
    ib!("lenha de carvalho palido descascada", "block/stripped_pale_oak_log", "block/stripped_pale_oak_log"),
    ibh!("escada de carvalho palido", "block/pale_oak_planks", "block/pale_oak_planks", -1.0),
    ibh!("laje de carvalho palido", "block/pale_oak_planks", "block/pale_oak_planks", 0.5),
    i!("cerca de carvalho palido", "item/pale_oak_fence"),
    i!("portao de carvalho palido", "item/pale_oak_fence_gate"),
    i!("porta de carvalho palido", "item/pale_oak_door"),
    i!("alcapao de carvalho palido", "block/pale_oak_trapdoor"),
    i!("botao de carvalho palido", "block/pale_oak_planks"),
    i!("placa de pressao de carvalho palido", "block/pale_oak_planks"),
    i!("placa de carvalho palido", "item/pale_oak_sign"),
    i!("aglomerado de resina", "item/resin_clump"),
    i!("tijolo de resina", "item/resin_brick"),
    ib!("tijolos de resina", "block/resin_bricks", "block/resin_bricks"),
    ibh!("escada de tijolos de resina", "block/resin_bricks", "block/resin_bricks", -1.0),
    ibh!("laje de tijolos de resina", "block/resin_bricks", "block/resin_bricks", 0.5),
    i!("muro de tijolos de resina", "item/resin_brick_wall"),
    ib!("bloco de resina", "block/resin_block", "block/resin_block"),
    i!("musgo palido pendurado", "item/pale_hanging_moss"),
    i!("tapete de musgo palido", "block/pale_moss_carpet"),
    i!("flor olho fechada", "block/closed_eyeblossom"),
    i!("flor olho aberta", "block/open_eyeblossom"),
    i!("muda de carvalho palido", "block/pale_oak_sapling"),
    ib!("tronco de selva", "block/jungle_log", "block/jungle_log_top"),
    ibt!("folhas de selva", "block/jungle_leaves", "block/jungle_leaves", TINT_FOLIAGE),
    ib!("tronco de acacia", "block/acacia_log", "block/acacia_log_top"),
    ibt!("folhas de acacia", "block/acacia_leaves", "block/acacia_leaves", TINT_FOLIAGE),
    ib!("arenito", "block/sandstone", "block/sandstone_top"),
    ib!("tnt", "block/tnt_side", "block/tnt_top"),
    i!("placa de pressao de pedra", "block/stone"),
    i!("caldeirao", "block/cauldron_side"),
    ib!("tabuas de pinheiro", "block/spruce_planks", "block/spruce_planks"),
    it!("grama alta", "block/short_grass", TINT_GRASS),
    i!("flor", "block/poppy"),
    i!("sementes de abobora", "item/pumpkin_seeds"),
    ib!("abobora", "block/pumpkin_side", "block/pumpkin_top"),
    ib!("abobora esculpida", "block/carved_pumpkin", "block/pumpkin_top"),
    ib!("lanterna de abobora", "block/jack_o_lantern", "block/pumpkin_top"),
    ib!("melancia", "block/melon_side", "block/melon_top"),
    ib!("farol", "block/beacon", "block/beacon"),
    ib!("composteira", "block/composter_side", "block/composter_top"),
    i!("rebolo", "block/grindstone_side"),
    i!("atril", "block/lectern_sides"),
    i!("suporte de pocoes", "block/brewing_stand_base"),
    ibh!("caminho de terra", "block/dirt_path_side", "block/dirt_path_top", 0.94),
    i!("funil", "block/hopper_outside"),
    ib!("lampada de redstone", "block/redstone_lamp", "block/redstone_lamp"),
    ib!("pistao", "block/piston_side", "block/piston_top"),
    i!("alavanca", "block/lever"),
    i!("botao de pedra", "block/stone"),
    i!("tocha de redstone", "block/redstone_torch"),
    i!("muda", "block/oak_sapling"),
    // Novos minérios: cubo isométrico como os demais minérios.
    ib!("minerio de esmeralda", "block/emerald_ore", "block/emerald_ore"),
    ib!("minerio de carvao de ardosia", "block/deepslate_coal_ore", "block/deepslate_coal_ore"),
    ib!("minerio de cobre de ardosia", "block/deepslate_copper_ore", "block/deepslate_copper_ore"),
    ib!("minerio de ferro de ardosia", "block/deepslate_iron_ore", "block/deepslate_iron_ore"),
    ib!("minerio de ouro de ardosia", "block/deepslate_gold_ore", "block/deepslate_gold_ore"),
    ib!("minerio de lapis de ardosia", "block/deepslate_lapis_ore", "block/deepslate_lapis_ore"),
    ib!("minerio de redstone de ardosia", "block/deepslate_redstone_ore", "block/deepslate_redstone_ore"),
    ib!("minerio de diamante de ardosia", "block/deepslate_diamond_ore", "block/deepslate_diamond_ore"),
    ib!("minerio de esmeralda de ardosia", "block/deepslate_emerald_ore", "block/deepslate_emerald_ore"),
    // Blocos faltantes (v12): ícone do item no pacote do David;
    // cerca/portão/muro/alçapão usam o sprite plano do item,
    // lanterna/trilho idem, pepita de ferro é material.
    i!("cerca de carvalho", "item/oak_fence"),
    i!("muro de pedregulho", "item/cobblestone_wall"),
    i!("portao de carvalho", "item/oak_fence_gate"),
    i!("alcapao de carvalho", "item/oak_trapdoor"),
    i!("lanterna", "item/lantern"),
    i!("trilho", "block/rail"),
    i!("pepita de ferro", "item/iron_nugget"),
];

// These sprites patch the two inventory menus only. The atlas and
// item_icons used by the approved hotbar and held items stay unchanged.
const MENU_FLAT_ICONS: &[(&str, &str)] = &[
    ("escama de tatu","item/armadillo_scute"),("pincel","item/brush"),("armadura de lobo","item/wolf_armor"),("escama de tartaruga","item/scute"),("capacete de tartaruga","item/turtle_helmet"),("ovo de tartaruga","block/turtle_egg"),("alga marinha","block/seagrass"),
    ("barco de carvalho", "item/oak_boat"),
    ("carrinho de mina", "item/minecart"),
    ("sela", "item/saddle"),
    ("beterraba", "item/beetroot"),
    ("sementes de beterraba", "item/beetroot_seeds"),
    ("sopa de beterraba", "item/beetroot_soup"),
    ("repetidor de redstone", "item/repeater"),
    ("comparador de redstone", "item/comparator"),
];

// Arte plana para a entidade do item, nunca para o bloco colocado
// ou a interface. Inclui itens cujo ícone atual só existe no menu.
const DROP_ITEM_ASSETS: &[(crate::item::ItemId, &str)] = {
    use crate::item::*;
    &[
        (ITEM_RABBIT_STEW,"item/rabbit_stew"),(ITEM_PUMPKIN_PIE,"item/pumpkin_pie"),(ITEM_POISONOUS_POTATO,"item/poisonous_potato"),
        (ITEM_COOKIE,"item/cookie"),(ITEM_SWEET_BERRIES,"item/sweet_berries"),(ITEM_GLOW_BERRIES,"item/glow_berries"),(crate::dye_palette::COCOA_BEANS_ITEM,"item/cocoa_beans"),
        (ITEM_AMETHYST_SHARD,"item/amethyst_shard"),(ITEM_SPYGLASS,"item/spyglass"),
        (ITEM_POINTED_DRIPSTONE,"item/pointed_dripstone"),
        (ITEM_ARMADILLO_SCUTE,"item/armadillo_scute"),(ITEM_BRUSH,"item/brush"),(ITEM_WOLF_ARMOR,"item/wolf_armor"),(crate::item::ITEM_TURTLE_SCUTE,"item/scute"),(crate::item::ITEM_TURTLE_HELMET,"item/turtle_helmet"),(crate::item::ITEM_TURTLE_EGG,"block/turtle_egg"),(crate::item::ITEM_SEAGRASS,"block/seagrass"),
        (ITEM_OAK_BOAT, "item/oak_boat"),
        (ITEM_MINECART, "item/minecart"),
        (ITEM_BEETROOT, "item/beetroot"),
        (ITEM_BEETROOT_SEEDS, "item/beetroot_seeds"),
        (ITEM_BEETROOT_SOUP, "item/beetroot_soup"),
        (ITEM_SADDLE, "item/saddle"),
        (ITEM_COD_BUCKET, "item/cod_bucket"),
        (ITEM_SALMON_BUCKET,"item/salmon_bucket"),
        (ITEM_PUFFERFISH_BUCKET,"item/pufferfish_bucket"),
        (ITEM_TROPICAL_FISH_BUCKET,"item/tropical_fish_bucket"),
        (ITEM_AXOLOTL_BUCKET,"item/axolotl_bucket"),
        (ITEM_GOAT_HORN,"item/goat_horn"),
        (ITEM_COOKED_COD, "item/cooked_cod"),
        (ITEM_RABBIT_HIDE, "item/rabbit_hide"),
        (ITEM_SLIME_BALL,"item/slime_ball"),
        (ITEM_CARROT_ON_A_STICK, "item/carrot_on_a_stick"),
        (ITEM_DRAGON_BREATH, "item/dragon_breath"),
        (ITEM_REPEATER, "item/repeater"),
        (ITEM_COMPARATOR, "item/comparator"),
        (ITEM_CAMPFIRE, "item/campfire"),
        (ITEM_LANTERN, "item/lantern"),
        (ITEM_SOUL_LANTERN, "item/soul_lantern"),
        (ITEM_SHULKER_BOX, "entity/shulker/shulker"),
        (ITEM_MUSHROOM_STEW,"item/mushroom_stew"),(ITEM_BOWL,"item/bowl"),
    ]
};

/// Um retângulo de cor uniforme, em pixels (direita/baixo exclusivos).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteRect {
    pub xyxy: [u32; 4],
    pub color: [u8; 4],
}

/// Sprite do HUD convertido uma vez em retângulos, preservando RGBA.
/// Áreas transparentes não geram geometria.
#[derive(Clone, Debug)]
pub struct HudSpriteMesh {
    pub width: u32,
    pub height: u32,
    pub rects: Vec<SpriteRect>,
}

impl HudSpriteMesh {
    pub fn bake(image: &Image) -> Self {
        let mut rects: Vec<SpriteRect> = Vec::new();
        let mut previous = HashMap::new();
        for y in 0..image.height {
            let mut current = HashMap::new();
            let mut x = 0;
            while x < image.width {
                let color = image.pixel(x, y);
                let mut end = x + 1;
                while end < image.width && image.pixel(end, y) == color {
                    end += 1;
                }
                if color[3] != 0 {
                    let key = (x, end, color);
                    let index = if let Some(&index) = previous.get(&key) {
                        let rect: &mut SpriteRect = &mut rects[index];
                        rect.xyxy[3] = y + 1;
                        index
                    } else {
                        rects.push(SpriteRect { xyxy: [x, y, end, y+1], color });
                        rects.len()-1
                    };
                    current.insert(key, index);
                }
                x = end;
            }
            previous = current;
        }
        Self { width: image.width, height: image.height, rects }
    }
}

#[derive(Clone, Debug)]
pub struct FurnaceArt {
    pub panel:HudSpriteMesh,
    pub lit:Option<HudSpriteMesh>,
    pub progress:Option<HudSpriteMesh>,
}

fn furnace_art(source:&Source,kind:&str)->Option<FurnaceArt> {
    let sheet=source.read_image(&texture_rel(&format!("gui/container/{kind}"))).ok()?;
    if sheet.width<256 || sheet.width!=sheet.height { return None; }
    let crop=|x:f32,y:f32,w:u32,h:u32| {
        sheet.crop_frac([x/256.,y/256.,w as f32/256.,h as f32/256.]).scaled_nearest(w,h)
    };
    let bake=|image:&Image| {
        let mesh=HudSpriteMesh::bake(image);
        (!mesh.rects.is_empty()).then_some(mesh)
    };
    let sprite=|name:&str,x:f32,y:f32,w:u32,h:u32| {
        source.read_image(&texture_rel(&format!("gui/sprites/container/{kind}/{name}"))).ok()
            .and_then(|image|bake(&image.scaled_nearest(w,h)))
            .or_else(||bake(&crop(x,y,w,h)))
    };
    Some(FurnaceArt { panel:bake(&crop(0.,0.,176,166))?,
        lit:sprite("lit_progress",176.,0.,14,14),
        progress:sprite("burn_progress",176.,14.,24,16) })
}

fn chest_panels(source:&Source)->[Option<HudSpriteMesh>;2] {
    let Ok(sheet)=source.read_image(&texture_rel("gui/container/generic_54")) else { return [None,None]; };
    if sheet.width<256 || sheet.width!=sheet.height { return [None,None]; }
    [3u32,6].map(|rows|{
        let top=rows*18+17;
        let upper=sheet.crop_frac([0.,0.,176./256.,top as f32/256.]).scaled_nearest(176,top);
        let lower=sheet.crop_frac([0.,126./256.,176./256.,96./256.]).scaled_nearest(176,96);
        let mut rgba=upper.rgba;
        rgba.extend_from_slice(&lower.rgba);
        rgba.resize((176*(top+97)*4) as usize,0);
        let mesh=HudSpriteMesh::bake(&Image { width:176,height:top+97,rgba });
        (!mesh.rects.is_empty()).then_some(mesh)
    })
}

/// Arte do navegador de avanços; somente da referência local.
#[derive(Clone, Debug, Default)]
pub struct AdvancementArt{
    pub window:Option<HudSpriteMesh>,
    pub frames:[[Option<HudSpriteMesh>;2];3],
    pub tabs:[[Option<HudSpriteMesh>;2];3],
    pub title_box:Option<HudSpriteMesh>,
    pub progress_box:[Option<HudSpriteMesh>;2],
    backgrounds:HashMap<String,HudSpriteMesh>,
}
impl AdvancementArt{
    pub fn background(&self,key:&str)->Option<&HudSpriteMesh>{self.backgrounds.get(key)}
}

/// Sprites de status do HUD vindos do pacote (tamanhos nativos;
/// o HUD rasteriza como quads, igual aos ícones procedurais).
#[derive(Clone, Debug, Default)]
pub struct HudSprites {
    pub hotbar: Option<HudSpriteMesh>,
    pub hotbar_selection: Option<HudSpriteMesh>,
    pub inventory_panel: Option<HudSpriteMesh>,
    pub creative_personal_panel: Option<HudSpriteMesh>,
    /// Linha, coluna e estado da aba; somente do JAR/pacote local.
    pub creative_category_tabs: [[[Option<HudSpriteMesh>; 2]; 7]; 2],
    pub crafting_panel: Option<HudSpriteMesh>,
    pub inventory_portrait: Option<portrait::InventoryPortrait>,
    pub recipe_book_panel: Option<HudSpriteMesh>,
    pub recipe_book_toggle: Option<HudSpriteMesh>,
    pub recipe_book_tabs: [Option<HudSpriteMesh>;2],
    pub recipe_book_filters: [Option<HudSpriteMesh>;2],
    pub recipe_toast: Option<HudSpriteMesh>,
    pub advancement_toast: Option<HudSpriteMesh>,
    pub advancement_screen: AdvancementArt,
    pub furnace_panels: [Option<FurnaceArt>;2],
    pub brewing_panel: Option<HudSpriteMesh>,
    pub brewing_progress: [Option<HudSpriteMesh>; 3],
    pub enchant_panel: Option<HudSpriteMesh>,
    pub enchant_buttons: [Option<HudSpriteMesh>; 3],
    pub enchant_level_icons: [[Option<HudSpriteMesh>; 3]; 2],
    pub anvil_panel: Option<HudSpriteMesh>,
    #[cfg(any(all(test,feature="qa-grindstone-app"),feature="qa-grindstone-runtime"))]
    pub grindstone_panel:Option<HudSpriteMesh>,
    #[cfg(all(feature="qa-stonecutter-core",any(test,feature="qa-stonecutter-runtime")))]
    pub stonecutter_panel: Option<HudSpriteMesh>,
    pub anvil_name_fields: [Option<HudSpriteMesh>; 2],
    pub anvil_error: Option<HudSpriteMesh>,
    /// Barra de comércio Java (desabilitada, habilitada), preparada apenas na leitura local.
    pub merchant_scroller: [Option<HudSpriteMesh>;2],
    pub chest_panels: [Option<HudSpriteMesh>;2],
    pub hopper_panel: Option<HudSpriteMesh>,
    pub dispenser_panel:Option<HudSpriteMesh>,
    #[cfg(feature="qa-equine-cargo-app")] pub equine_panels:[Option<HudSpriteMesh>;2],
    pub inventory_font: HashMap<char, HudSpriteMesh>,
    pub equipment_placeholders: [Option<HudSpriteMesh>; 5],
    pub heart_container: Option<Image>,
    pub heart_full: Option<Image>,
    pub heart_half: Option<Image>,
    pub heart_absorbing_full: Option<Image>,
    pub heart_absorbing_half: Option<Image>,
    pub heart_poisoned_full: Option<Image>,
    pub heart_poisoned_half: Option<Image>,
    pub heart_withered_full: Option<Image>,
    pub heart_withered_half: Option<Image>,
    pub effect_icons: [Option<HudSpriteMesh>;23],
    pub effect_hud_background: Option<HudSpriteMesh>,
    pub effect_inventory_large: Option<HudSpriteMesh>,
    pub effect_inventory_small: Option<HudSpriteMesh>,
    pub armor_empty: Option<Image>,
    pub armor_half: Option<Image>,
    pub armor_full: Option<Image>,
    pub food_container: Option<Image>,
    pub food_full: Option<Image>,
    pub food_half: Option<Image>,
    pub food_hunger_container: Option<Image>,
    pub food_hunger_full: Option<Image>,
    pub food_hunger_half: Option<Image>,
    pub air: Option<Image>,
    pub air_bursting: Option<Image>,
    pub xp_background: Option<Image>,
    pub xp_progress: Option<Image>,
}

impl HudSprites {
    fn loaded_names(&self) -> Vec<&'static str> {
        let all: [(&str, &Option<Image>); 22] = [
            ("coracao-fundo", &self.heart_container),
            ("coracao-cheio", &self.heart_full),
            ("coracao-metade", &self.heart_half),
            ("coracao-absorção-cheio", &self.heart_absorbing_full),
            ("coracao-absorção-metade", &self.heart_absorbing_half),
            ("coracao-veneno-cheio", &self.heart_poisoned_full),
            ("coracao-veneno-metade", &self.heart_poisoned_half),
            ("coracao-murcha-cheio", &self.heart_withered_full),
            ("coracao-murcha-metade", &self.heart_withered_half),
            ("armadura-vazia", &self.armor_empty),
            ("armadura-metade", &self.armor_half),
            ("armadura-cheia", &self.armor_full),
            ("fome-fundo", &self.food_container),
            ("fome-cheia", &self.food_full),
            ("fome-metade", &self.food_half),
            ("fome-efeito-fundo", &self.food_hunger_container),
            ("fome-efeito-cheia", &self.food_hunger_full),
            ("fome-efeito-metade", &self.food_hunger_half),
            ("ar", &self.air),
            ("ar-estourando", &self.air_bursting),
            ("xp-fundo", &self.xp_background),
            ("xp-progresso", &self.xp_progress),
        ];
        let mut names: Vec<_> = all.iter().filter(|(_, img)| img.is_some()).map(|(name, _)| *name).collect();
        if self.hotbar.is_some() && self.hotbar_selection.is_some() {
            names.extend(["barra-rapida", "seletor-barra"]);
        }
        if self.effect_icons.iter().any(Option::is_some) { names.push("efeitos-ativos"); }
        if self.inventory_panel.is_some() { names.push("inventario-pessoal"); }
        if self.creative_personal_panel.is_some() { names.push("inventario-pessoal-criativo"); }
        if self.inventory_portrait.is_some() { names.push("retrato-inventario"); }
        names
    }
}

/// Origem efetiva do desenho em cada célula do Criativo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreativeIconArt {
    LocalSprite,
    LocalLegacy,
    TechCraft,
    Procedural,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreativeIconEntry {
    pub id: crate::item::ItemId,
    pub name: &'static str,
    pub art: CreativeIconArt,
}

/// Resumo do carregamento (vai para o `jogo.log`, sem spam: uma
/// linha de totais + no máximo uma linha de faltantes).
#[derive(Clone, Debug, Default)]
pub struct PackReport {
    pub source: String,
    pub tiles_loaded: usize,
    pub tiles_mapped: usize,
    pub tiles_missing: Vec<String>,
    pub items_loaded: usize,
    pub inventory_models_loaded: usize,
    pub inventory_placement_icons: usize,
    pub inventory_models_missing: Vec<&'static str>,
    pub creative_icons: Vec<CreativeIconEntry>,
    pub items_mapped: usize,
    pub hud_loaded: Vec<&'static str>,
    pub sheets_loaded: usize,
    pub sheets_mapped: usize,
    pub warnings: Vec<String>,
}

/// Pacote já decodificado e pronto para uso (tiles 64×64, ícones
/// 16×16, sprites no tamanho nativo). Carregado uma vez, na
/// primeira utilização; o HUD só consulta os mapas.
pub struct TexturePack {
    pub report: PackReport,
    pub(crate) source_path: PathBuf,
    #[cfg(feature="visual-approved-native-rigs")]
    panda_art_status: [Option<bool>;2],
    tiles: HashMap<u16, Image>,
    item_icons: HashMap<&'static str, Image>,
    pub(crate) drop_icons: Vec<(crate::item::ItemId, Image)>,
    inventory_cubes: HashMap<&'static str, Image>,
    inventory_models: HashMap<&'static str, inventory_models::InventoryModelSprite>,
    menu_icon_atlas: Option<Image>,
    compass_hud: Vec<HudSpriteMesh>,
    #[cfg(feature="qa-recovery-compass-runtime")]
    recovery_hud:Vec<HudSpriteMesh>,
    #[cfg(feature="qa-recovery-native-items")] native_recovery_hud:Vec<HudSpriteMesh>,
    #[cfg(feature="qa-recovery-native-items")] native_echo_hud:Option<HudSpriteMesh>,
    hud: HudSprites,
    sheets: HashMap<crate::mob_model::EntitySheet, Image>,
    pub paintings: crate::painting::Catalog,
}

// Padding transparente de 1 px evita cruzar células no limite
// dos triângulos. Dimensões RGBA8 limitadas a 800x1600 (5,12 MB).
fn pack_menu_icon_atlas(models: &mut HashMap<&'static str,inventory_models::InventoryModelSprite>) -> Option<Image> {
    const SIZE:usize=48;
    const PITCH:usize=50;
    const COLS:usize=16;
    let mut names: Vec<_>=models.iter().filter_map(|(&name,model)|
        model.atlas_image.as_ref().filter(|img| img.width==48 && img.height==48
            && img.rgba.chunks_exact(4).any(|p|p[3]!=0)).map(|_|name)).collect();
    names.sort_unstable();
    if names.is_empty() { return None; }
    names.truncate(COLS*32);
    let width=names.len().min(COLS)*PITCH;
    let height=names.len().div_ceil(COLS)*PITCH;
    let mut rgba=vec![0;width*height*4];
    for (i,name) in names.into_iter().enumerate() {
        let (x,y)=((i%COLS)*PITCH+1,(i/COLS)*PITCH+1);
        let model=models.get_mut(name)?;
        let src=model.atlas_image.take()?;
        for row in 0..SIZE {
            let offset=((row+y)*width+x)*4;
            rgba[offset..offset+SIZE*4].copy_from_slice(&src.rgba[row*SIZE*4..(row+1)*SIZE*4]);
        }
        model.atlas_uv=Some([x as f32,y as f32,(x+SIZE) as f32,(y+SIZE) as f32]);
    }
    for model in models.values_mut() { model.atlas_image=None; }
    Some(Image { width:width as u32,height:height as u32,rgba })
}

impl TexturePack {
    #[cfg(feature="visual-approved-native-rigs")]
    pub(crate) fn panda_art_status(&self)->[Option<bool>;2]{self.panda_art_status}
    pub fn tile(&self, tile: u16) -> Option<&Image> {
        self.tiles.get(&tile)
    }

    pub fn lingering_particles_present(&self)->bool{
        (0..8).all(|i|self.tiles.contains_key(&(tex::TILE_LINGERING_PARTICLE_FIRST+i)))
    }
    #[cfg(feature="qa-recovery-compass-runtime")]
    pub fn recovery_compass_sprite(&self,frame:u8)->Option<&HudSpriteMesh>{self.recovery_hud.get(usize::from(frame))}
    #[cfg(feature="qa-recovery-native-items")]
    pub fn native_recovery_sprite(&self,frame:u8)->Option<&HudSpriteMesh>{self.native_recovery_hud.get(usize::from(frame))}
    #[cfg(feature="qa-recovery-native-items")]
    pub fn native_echo_sprite(&self)->Option<&HudSpriteMesh>{self.native_echo_hud.as_ref()}
    pub fn item_icon(&self, name: &str) -> Option<&Image> {
        self.item_icons.get(name)
    }

    /// Projeção dos cubos somente no inventário pessoal; não altera a barra.
    #[cfg(feature="qa-chiseled-bookshelf-runtime")]
    pub(crate) fn install_shelf_item_icon(&mut self,jar:&Path)->bool{
        // Scope-only: do not repack any normal menu atlas or synthesize art.
        let Ok(source)=Source::open(jar)else{return false;};
        let Some(mut sprite)=inventory_models::bake_shelf_item(&source)else{return false;};
        sprite.atlas_image=None;sprite.atlas_uv=None;sprite.dense_grid=None;
        self.inventory_models.insert(crate::chiseled_bookshelf_runtime::ITEM_NAME,sprite);true
    }
    pub fn inventory_model_sprite(&self, name: &str) -> Option<&HudSpriteMesh> {
        self.inventory_models.get(name).map(|m| &m.inventory)
    }

    /// Same local Java model, with a bounded cached mesh for dense catalogs.
    pub fn creative_model_sprite(&self, name: &str) -> Option<&HudSpriteMesh> {
        self.inventory_models.get(name).map(|m| m.dense_grid.as_ref().unwrap_or(&m.inventory))
    }

    pub fn menu_icon_atlas(&self) -> Option<&Image> { self.menu_icon_atlas.as_ref() }
    /// UVs em texels. Só a geometria 3D usa o atlas de 48 px.
    pub fn menu_icon_atlas_uv(&self,name:&str) -> Option<[f32;4]> {
        self.inventory_models.get(name)?.atlas_uv
    }

    /// A mesma fase física já usada no HUD, em sprites nativos para os inventários.
    pub fn inventory_compass_sprite(&self, frame: u8) -> Option<&HudSpriteMesh> {
        self.compass_hud.get(usize::from(frame % crate::compass::FRAMES))
    }

    pub fn inventory_icon(&self, name: &str) -> Option<&Image> {
        self.inventory_cubes.get(name).or_else(|| self.item_icons.get(name))
    }

    pub fn hud(&self) -> &HudSprites {
        &self.hud
    }

    /// Folha de entidade 64×64 (camada do atlas), se o pacote tem.
    pub fn sheet(&self, sheet: crate::mob_model::EntitySheet) -> Option<&Image> {
        self.sheets.get(&sheet)
    }
}

fn texture_rel(path: &str) -> String {
    format!("assets/minecraft/textures/{path}.png")
}

/// Monta a imagem de um spec: primeiro candidato que existir,
/// recorte/quadro animado, overlay tingido composto ou tingimento
/// da base. `None` = pacote não tem (fallback procedural).
/// Candidatos de um overlay, em ordem. Os olhos da aranha moram
/// em `entity/spider_eyes.png` no pacote real (fora da pasta
/// `entity/spider/`); o caminho antigo fica como fallback para
/// pacotes que o organizem dentro da pasta da aranha.
fn overlay_candidates(path: &str) -> [&str; 2] {
    match path {
        "entity/spider_eyes" | "entity/spider/spider_eyes" => {
            ["entity/spider_eyes", "entity/spider/spider_eyes"]
        }
        other => [other, other],
    }
}

fn build_spec_image(
    source: &Source,
    paths: &[&str],
    tint: Option<[u8; 3]>,
    overlay: Option<&str>,
    crop: Option<[f32; 4]>,
    warnings: &mut Vec<String>,
) -> Option<Image> {
    let mut base = None;
    for path in paths {
        match source.read_image(&texture_rel(path)) {
            Ok(image) => {
                base = Some(image);
                break;
            }
            Err(error) => {
                if !error.starts_with("ausente") {
                    warnings.push(error);
                }
            }
        }
    }
    let base = base?;
    let base = match crop {
        Some(frac) => base.crop_frac(frac),
        None => base.first_frame(),
    };
    if let Some(overlay_path) = overlay {
        let overlay_loaded = overlay_candidates(overlay_path)
            .iter()
            .find_map(|candidate| source.read_image(&texture_rel(candidate)).ok());
        if let Some(overlay_image) = overlay_loaded {
            // Overlay de folha de entidade (olhos, avental, lã) usa
            // o mesmo recorte da base; overlay de bloco/item é a
            // textura inteira (primeiro quadro se animada).
            let overlay_image = match crop {
                Some(frac) => overlay_image.crop_frac(frac),
                None => overlay_image.first_frame(),
            };
            let overlay_image = match tint {
                Some(tint) => overlay_image.tinted(tint),
                None => overlay_image,
            };
            let overlay_image = overlay_image.scaled(base.width, base.height);
            return Some(base.composite(&overlay_image));
        }
        // Sem overlay não tinge a base: lateral da grama ficaria
        // terra verde e a poção, vidro colorido.
        return Some(base);
    }
    Some(match tint {
        Some(tint) => base.tinted(tint),
        None => base,
    })
}

/// Camadas do starfield do portal do End no vanilla: (escala,
/// rotação em graus, multiplicador RGB) das 15 camadas de
/// `entity/end_portal`. A camada 0 também tinge o fundo
/// `environment/end_sky`.
const END_PORTAL_LAYERS: [(f32, f32, [f32; 3]); 15] = [
    (8.5, 20.0, [0.022087, 0.098399, 0.110818]),
    (8.0, 44.0, [0.011892, 0.095924, 0.089485]),
    (7.5, 72.0, [0.027636, 0.101689, 0.100326]),
    (7.0, 104.0, [0.046564, 0.109883, 0.114838]),
    (6.5, 140.0, [0.064901, 0.117696, 0.097189]),
    (6.0, 180.0, [0.063761, 0.086895, 0.123646]),
    (5.5, 224.0, [0.084817, 0.111994, 0.166380]),
    (5.0, 272.0, [0.097489, 0.154120, 0.091064]),
    (4.5, 324.0, [0.106152, 0.131144, 0.195191]),
    (4.0, 20.0, [0.097721, 0.110188, 0.187229]),
    (3.5, 80.0, [0.133516, 0.138278, 0.148582]),
    (3.0, 144.0, [0.070006, 0.243332, 0.235792]),
    (2.5, 212.0, [0.196766, 0.142899, 0.214696]),
    (2.0, 284.0, [0.047281, 0.315338, 0.321970]),
    (1.5, 0.0, [0.204675, 0.390010, 0.302066]),
];

/// Amostra nearest com wrap nos dois eixos (o endereçamento que o
/// shader do starfield usa); `u`/`v` em unidades de textura.
fn sample_wrap(image: &Image, u: f32, v: f32) -> [u8; 4] {
    let x = (u.rem_euclid(1.0) * image.width as f32) as u32 % image.width.max(1);
    let y = (v.rem_euclid(1.0) * image.height as f32) as u32 % image.height.max(1);
    image.pixel(x, y)
}

/// Compõe o tile do portal do End como o vanilla o desenha, em vez
/// de usar `entity/end_portal` como textura de bloco comum.
///
/// Essa folha (256×256) não é a textura do bloco: é só o padrão de
/// estrelas de UMA camada do starfield. O vanilla soma 15 camadas
/// dela (escala/rotação/cor próprias, em espaço de tela, com
/// deslocamento no tempo) sobre o fundo `environment/end_sky`
/// tingido, e emite o resultado opaco — o alpha da folha nem entra.
/// Mapear a folha direto no tile (o comportamento anterior) dava
/// uma lâmina quase preta, com as estrelas apagadas pela média de
/// caixa 256→64 e repetidas idênticas em cada bloco: a textura
/// "bugada" do teste da Geral 24.
///
/// Aqui a soma é bakeada uma vez no carregamento do pacote, na
/// resolução cheia da folha (sem média de caixa), com o tempo
/// congelado num deslocamento fixo por camada. A escala vanilla é
/// em espaço de tela; dividida por 3 aproxima a densidade vista
/// num portal 3×3. Sem `end_sky` no pacote, o fundo fica preto,
/// como o fundo do starfield sem a textura do céu.
fn compose_end_portal_tile(stars: &Image, sky: Option<&Image>) -> Image {
    let size = tex::TILE_SIZE;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32;
            let v = (y as f32 + 0.5) / size as f32;
            let mut acc = [0.0f32; 3];
            if let Some(sky) = sky {
                // O shader amostra o céu com o v de tela invertido.
                let base = sample_wrap(sky, u, 1.0 - v);
                for c in 0..3 {
                    acc[c] += base[c] as f32 * END_PORTAL_LAYERS[0].2[c];
                }
            }
            for (index, &(scale, rotation, color)) in END_PORTAL_LAYERS.iter().enumerate() {
                let n = index as f32 + 1.0;
                let (sin, cos) = rotation.to_radians().sin_cos();
                let (du, dv) = (u - 0.5, v - 0.5);
                let s = scale / 3.0;
                // Deslocamento horizontal 17/n do vanilla; o vertical
                // é o tempo congelado (constante áurea p/ decorrelacionar).
                let su = (du * cos - dv * sin) * s + 17.0 / n;
                let sv = (du * sin + dv * cos) * s + n * 0.618_034;
                let star = sample_wrap(stars, su, sv);
                for c in 0..3 {
                    acc[c] += star[c] as f32 * color[c];
                }
            }
            let o = ((y * size + x) * 4) as usize;
            for c in 0..3 {
                rgba[o + c] = acc[c].clamp(0.0, 255.0).round() as u8;
            }
            rgba[o + 3] = 255;
        }
    }
    Image { width: size, height: size, rgba }
}

/// Tira de água Java: sprites quadrados, quadros consecutivos.
fn water_frames(image: &Image) -> Option<Vec<Image>> {
    let side = image.width;
    if side == 0 || image.height < side || image.height % side != 0 { return None; }
    let count = image.height / side;
    // Suporta sprite estático de resource pack; os oficiais têm 32.
    if count != 1 && count != u32::from(tex::WATER_ANIM_FRAMES) { return None; }
    let stride = (side as usize).checked_mul(side as usize)?.checked_mul(4)?;
    if image.rgba.len() != stride.checked_mul(count as usize)? { return None; }
    Some((0..usize::from(tex::WATER_ANIM_FRAMES)).map(|i| {
        let index = (i % count as usize) * stride;
        Image { width: side, height: side, rgba: image.rgba[index..index+stride].to_vec() }
            .tinted(TINT_WATER)
            .scaled_nearest(tex::TILE_SIZE, tex::TILE_SIZE)
    }).collect())
}

fn load_inventory_font(source: &Source) -> HashMap<char, HudSpriteMesh> {
    let Ok(sheet) = source.read_image(&texture_rel("font/ascii")) else {
        return HashMap::new();
    };
    if sheet.width != sheet.height || sheet.width < 128 || sheet.width % 128 != 0 {
        return HashMap::new();
    }
    let mut positions = HashMap::new();
    for code in 32u8..127 {
        positions.insert(code as char, (usize::from(code % 16), usize::from(code / 16)));
    }
    for path in ["assets/minecraft/font/default.json", "assets/minecraft/font/include/default.json"] {
        let Some(data) = source.read(path) else { continue; };
        let Ok(root) = crate::vanilla_data::parse_json(&data) else { continue; };
        let Some(providers) = root.get("providers").and_then(|n| n.as_arr()) else { continue; };
        for provider in providers {
            if provider.get("file").and_then(|v| v.as_str()) != Some("minecraft:font/ascii.png") {
                continue;
            }
            let Some(rows) = provider.get("chars").and_then(|v| v.as_arr()) else { continue; };
            for (y, row) in rows.iter().take(16).enumerate() {
                for (x, ch) in row.as_str().unwrap_or("").chars().take(16).enumerate() {
                    if ch != '\0' { positions.insert(ch, (x, y)); }
                }
            }
        }
    }
    // O mapa local é lido uma vez; nomes de itens e rótulos podem usar
    // quaisquer caracteres realmente presentes nas 256 células do atlas.
    positions.into_iter().filter_map(|(ch,(x,y))| {
        if ch == ' ' {
            return Some((ch, HudSpriteMesh { width: 3, height: 8, rects: Vec::new() }));
        }
        let image = sheet.crop_frac([x as f32 / 16., y as f32 / 16., 1. / 16., 1. / 16.])
            .scaled_nearest(8, 8);
        let mut glyph = HudSpriteMesh::bake(&image);
        glyph.width = glyph.rects.iter().map(|r| r.xyxy[2]).max()?.max(1);
        Some((ch, glyph))
    }).collect()
}

fn load_hud_sprites(source: &Source, warnings: &mut Vec<String>) -> HudSprites {
    let sprite = |path: &str, warnings: &mut Vec<String>| -> Option<Image> {
        match source.read_image(&texture_rel(path)) {
            Ok(image) => Some(image.first_frame()),
            Err(error) => {
                if !error.starts_with("ausente") {
                    warnings.push(error);
                }
                None
            }
        }
    };
    let baked=|path:&str,w:u32,h:u32,warnings:&mut Vec<String>|->Option<HudSpriteMesh>{
        sprite(path,warnings).filter(|image|image.width>=w&&image.height>=h
            &&u64::from(image.width)*u64::from(h)==u64::from(image.height)*u64::from(w))
            .map(|image|HudSpriteMesh::bake(&image.scaled_nearest(w,h)))
            .filter(|mesh|!mesh.rects.is_empty())
    };
    let mut advancement_screen=AdvancementArt{
        window:sprite("gui/advancements/window",warnings)
            .filter(|image|image.width==image.height&&image.width>=256)
            .map(|image|HudSpriteMesh::bake(&image.crop_frac([0.,0.,252./256.,140./256.]).scaled_nearest(252,140)))
            .filter(|mesh|!mesh.rects.is_empty()),
        frames:std::array::from_fn(|i|std::array::from_fn(|j|{
            let frame=["task","goal","challenge"][i];let state=["unobtained","obtained"][j];
            baked(&format!("gui/sprites/advancements/{frame}_frame_{state}"),26,26,warnings)
        })),
        tabs:std::array::from_fn(|i|std::array::from_fn(|j|{
            let side=["left","middle","right"][i];let selected=if j==1{"_selected"}else{""};
            baked(&format!("gui/sprites/advancements/tab_above_{side}{selected}"),28,32,warnings)
        })),
        title_box:baked("gui/sprites/advancements/title_box",200,26,warnings),
        progress_box:["unobtained","obtained"].map(|state|baked(&format!("gui/sprites/advancements/box_{state}"),200,26,warnings)),
        backgrounds:HashMap::new(),
    };
    for name in ["stone","adventure","husbandry","nether","end"]{
        if let Some(mesh)=baked(&format!("gui/advancements/backgrounds/{name}"),16,16,warnings){
            advancement_screen.backgrounds.insert(format!("minecraft:textures/gui/advancements/backgrounds/{name}.png"),mesh);
        }
    }
    let mut hud = HudSprites {
        hotbar: sprite("gui/sprites/hud/hotbar", warnings).map(|image| HudSpriteMesh::bake(&image)),
        hotbar_selection: sprite("gui/sprites/hud/hotbar_selection", warnings).map(|image| HudSpriteMesh::bake(&image)),
        inventory_panel: sprite("gui/container/inventory", warnings)
            .filter(|image| image.width >= 256 && image.width == image.height)
            .map(|image| image.crop_frac([0., 0., 176. / 256., 166. / 256.]))
            .map(|panel| HudSpriteMesh::bake(&panel.scaled_nearest(176, 166))),
        creative_personal_panel: sprite("gui/container/creative_inventory/tab_inventory", warnings)
            .filter(|image| image.width >= 256 && image.width == image.height && image.width % 256 == 0)
            .map(|image| image.crop_frac([0.,0.,195./256.,136./256.]).scaled_nearest(195,136))
            .map(|panel| HudSpriteMesh::bake(&panel))
            .filter(|panel| !panel.rects.is_empty()),
        creative_category_tabs: std::array::from_fn(|row| std::array::from_fn(|col|
            std::array::from_fn(|active| {
                let side = if row == 0 { "top" } else { "bottom" };
                let state = if active == 0 { "unselected" } else { "selected" };
                sprite(&format!("gui/sprites/container/creative_inventory/tab_{side}_{state}_{}", col + 1), warnings)
                    .map(|image| HudSpriteMesh::bake(&image))
                    .filter(|mesh| !mesh.rects.is_empty())
            })
        )),
        crafting_panel: sprite("gui/container/crafting_table", warnings)
            .filter(|image| image.width>=256 && image.width==image.height)
            .map(|image| image.crop_frac([0.,0.,176./256.,166./256.]))
            .map(|image| HudSpriteMesh::bake(&image.scaled_nearest(176,166))),
        inventory_portrait: None,
        recipe_book_panel: sprite("gui/recipe_book",warnings)
            .filter(|image| image.width>=256 && image.width==image.height)
            .map(|image| image.crop_frac([0.,0.,147./256.,166./256.]))
            .map(|image| HudSpriteMesh::bake(&image.scaled_nearest(147,166))),
        recipe_book_toggle: sprite("gui/sprites/recipe_book/button",warnings)
            .map(|image| HudSpriteMesh::bake(&image.scaled_nearest(20,18))),
        recipe_book_tabs: ["tab","tab_selected"].map(|name|
            sprite(&format!("gui/sprites/recipe_book/{name}"),warnings)
                .map(|image|HudSpriteMesh::bake(&image.scaled_nearest(25,26)))),
        recipe_book_filters: ["filter_disabled","filter_enabled"].map(|name|
            sprite(&format!("gui/sprites/recipe_book/{name}"),warnings)
                .map(|image|HudSpriteMesh::bake(&image.scaled_nearest(24,18)))),
        recipe_toast: sprite("gui/sprites/toast/recipe",warnings)
            .map(|image|HudSpriteMesh::bake(&image.scaled_nearest(160,32))),
        advancement_toast: sprite("gui/sprites/toast/advancement",warnings)
            .map(|image|HudSpriteMesh::bake(&image.scaled_nearest(160,32))),
        advancement_screen,
        furnace_panels: ["furnace","smoker"].map(|kind|furnace_art(source,kind)),
        brewing_panel: sprite("gui/container/brewing_stand",warnings)
            .filter(|image| image.width >= 256 && image.width == image.height)
            .map(|image| image.crop_frac([0.,0.,176./256.,166./256.]))
            .map(|image| HudSpriteMesh::bake(&image.scaled_nearest(176,166)))
            .filter(|image| !image.rects.is_empty()),
        brewing_progress: [("brew_progress",9,28),("fuel_length",18,5),("bubbles",12,29)]
            .map(|(name,w,h)| sprite(&format!("gui/sprites/container/brewing_stand/{name}"),warnings)
                .map(|image| HudSpriteMesh::bake(&image.scaled_nearest(w,h)))),
        enchant_panel: sprite("gui/container/enchanting_table", warnings)
            .filter(|image| image.width >= 256 && image.width == image.height)
            .map(|image| image.crop_frac([0.,0.,176./256.,166./256.]))
            .map(|image| HudSpriteMesh::bake(&image.scaled_nearest(176,166)))
            .filter(|image| !image.rects.is_empty()),
        enchant_buttons: ["enchantment_slot_disabled","enchantment_slot","enchantment_slot_highlighted"]
            .map(|name| sprite(&format!("gui/sprites/container/enchanting_table/{name}"),warnings)
                .map(|image| HudSpriteMesh::bake(&image.scaled_nearest(108,19)))),
        enchant_level_icons: ["_disabled",""].map(|suffix| [1,2,3].map(|level|
            sprite(&format!("gui/sprites/container/enchanting_table/level_{level}{suffix}"),warnings)
                .map(|image| HudSpriteMesh::bake(&image.scaled_nearest(16,16))))),
        #[cfg(all(feature="qa-stonecutter-core",any(test,feature="qa-stonecutter-runtime")))]
        stonecutter_panel: sprite("gui/container/stonecutter",warnings)
            .filter(|image|image.width>=256&&image.width==image.height)
            .map(|image|image.crop_frac([0.,0.,176./256.,166./256.]))
            .map(|image|HudSpriteMesh::bake(&image.scaled_nearest(176,166)))
            .filter(|panel|!panel.rects.is_empty()),
        #[cfg(any(all(test,feature="qa-grindstone-app"),feature="qa-grindstone-runtime"))]
        grindstone_panel:{
            let enabled=cfg!(test);
            #[cfg(feature="qa-grindstone-runtime")]
            let enabled=enabled||crate::launch_root::authenticated_grindstone_root().is_some();
            if enabled{sprite("gui/container/grindstone",warnings)
                .filter(|image|image.width>=256&&image.width==image.height)
                .map(|image|image.crop_frac([0.,0.,176./256.,166./256.]))
                .map(|image|HudSpriteMesh::bake(&image.scaled_nearest(176,166)))
                .filter(|panel|!panel.rects.is_empty())}else{None}
        },
        anvil_panel: sprite("gui/container/anvil", warnings)
            .filter(|image| image.width >= 256 && image.width == image.height)
            .map(|image| image.crop_frac([0., 0., 176./256., 166./256.]))
            .map(|panel| HudSpriteMesh::bake(&panel.scaled_nearest(176, 166)))
            .filter(|panel| !panel.rects.is_empty()),
        anvil_name_fields: ["text_field_disabled", "text_field"].map(|name|
            sprite(&format!("gui/sprites/container/anvil/{name}"), warnings)
                .map(|image| HudSpriteMesh::bake(&image.scaled_nearest(110, 16)))),
        anvil_error: sprite("gui/sprites/container/anvil/error", warnings)
            .map(|image| HudSpriteMesh::bake(&image.scaled_nearest(28, 21))),
        merchant_scroller: ["scroller_disabled","scroller"].map(|name|
            sprite(&format!("gui/sprites/container/villager/{name}"),warnings)
                .filter(|image|image.width>=6&&image.width%6==0&&image.height==image.width/6*27)
                .map(|image|HudSpriteMesh::bake(&image.scaled_nearest(6,27)))
                .filter(|mesh|!mesh.rects.is_empty())),
        chest_panels: chest_panels(source),
        hopper_panel: source.read_image(&texture_rel("gui/container/hopper")).ok()
            .filter(|sheet|sheet.width>=256 && sheet.width==sheet.height)
            .map(|sheet|sheet.crop_frac([0.,0.,176./256.,133./256.]).scaled_nearest(176,133))
            .map(|panel|HudSpriteMesh::bake(&panel))
            .filter(|mesh|!mesh.rects.is_empty()),
        dispenser_panel:source.read_image(&texture_rel("gui/container/dispenser")).ok()
            .filter(|sheet|sheet.width>=256&&sheet.width==sheet.height)
            .map(|sheet|sheet.crop_frac([0.,0.,176./256.,166./256.]).scaled_nearest(176,166))
            .map(|panel|HudSpriteMesh::bake(&panel)).filter(|mesh|!mesh.rects.is_empty()),
        #[cfg(feature="qa-equine-cargo-app")] equine_panels: source.read_image(&texture_rel("gui/container/horse")).ok().map_or([None,None],|sheet|equine_panels_from_sheet(&sheet)),
        inventory_font: load_inventory_font(source),
        equipment_placeholders: ["helmet", "chestplate", "leggings", "boots", "shield"]
            .map(|name| sprite(&format!("item/empty_armor_slot_{name}"), warnings)
                .map(|image| HudSpriteMesh::bake(&image.scaled_nearest(16, 16)))),
        heart_container: sprite("gui/sprites/hud/heart/container", warnings),
        heart_full: sprite("gui/sprites/hud/heart/full", warnings),
        heart_half: sprite("gui/sprites/hud/heart/half", warnings),
        heart_absorbing_full: sprite("gui/sprites/hud/heart/absorbing_full", warnings),
        heart_absorbing_half: sprite("gui/sprites/hud/heart/absorbing_half", warnings),
        heart_poisoned_full: sprite("gui/sprites/hud/heart/poisoned_full", warnings),
        heart_poisoned_half: sprite("gui/sprites/hud/heart/poisoned_half", warnings),
        heart_withered_full: sprite("gui/sprites/hud/heart/withered_full", warnings),
        heart_withered_half: sprite("gui/sprites/hud/heart/withered_half", warnings),
        effect_icons: crate::alchemy::EffectKind::ALL.map(|kind|
            sprite(&format!("mob_effect/{}",kind.asset_key()),warnings)
                .map(|image|HudSpriteMesh::bake(&image.scaled_nearest(18,18)))
                .filter(|mesh|!mesh.rects.is_empty())),
        effect_hud_background: sprite("gui/sprites/hud/effect_background",warnings)
            .map(|image|HudSpriteMesh::bake(&image.scaled_nearest(24,24))),
        effect_inventory_large: sprite("gui/sprites/container/inventory/effect_background_large",warnings)
            .map(|image|HudSpriteMesh::bake(&image.scaled_nearest(120,32))),
        effect_inventory_small: sprite("gui/sprites/container/inventory/effect_background_small",warnings)
            .map(|image|HudSpriteMesh::bake(&image.scaled_nearest(32,32))),
        armor_empty: sprite("gui/sprites/hud/armor_empty", warnings),
        armor_half: sprite("gui/sprites/hud/armor_half", warnings),
        armor_full: sprite("gui/sprites/hud/armor_full", warnings),
        food_container: sprite("gui/sprites/hud/food_empty", warnings),
        food_full: sprite("gui/sprites/hud/food_full", warnings),
        food_half: sprite("gui/sprites/hud/food_half", warnings),
        food_hunger_container: sprite("gui/sprites/hud/food_empty_hunger", warnings),
        food_hunger_full: sprite("gui/sprites/hud/food_full_hunger", warnings),
        food_hunger_half: sprite("gui/sprites/hud/food_half_hunger", warnings),
        air: sprite("gui/sprites/hud/air", warnings),
        air_bursting: sprite("gui/sprites/hud/air_bursting", warnings),
        xp_background: sprite("gui/sprites/hud/experience_bar_background", warnings),
        xp_progress: sprite("gui/sprites/hud/experience_bar_progress", warnings),
    };
    // Fallback p/ pacote antigo (pré-1.20.2): atlas gui/icons.png.
    if hud.heart_full.is_none() || hud.xp_background.is_none() {
        if let Ok(icons) = source.read_image(&texture_rel("gui/icons")) {
            let crop = |x: u32, y: u32, w: u32, h: u32| -> Option<Image> {
                if icons.width >= x + w && icons.height >= y + h {
                    Some(icons.crop_frac([
                        x as f32 / icons.width as f32,
                        y as f32 / icons.height as f32,
                        w as f32 / icons.width as f32,
                        h as f32 / icons.height as f32,
                    ]))
                } else {
                    None
                }
            };
            hud.heart_container = hud.heart_container.or_else(|| crop(16, 0, 9, 9));
            hud.heart_full = hud.heart_full.or_else(|| crop(52, 0, 9, 9));
            hud.heart_half = hud.heart_half.or_else(|| crop(61, 0, 9, 9));
            hud.food_container = hud.food_container.or_else(|| crop(16, 27, 9, 9));
            hud.food_full = hud.food_full.or_else(|| crop(52, 27, 9, 9));
            hud.food_half = hud.food_half.or_else(|| crop(61, 27, 9, 9));
            hud.air = hud.air.or_else(|| crop(16, 18, 9, 9));
            hud.air_bursting = hud.air_bursting.or_else(|| crop(25, 18, 9, 9));
            hud.xp_background = hud.xp_background.or_else(|| crop(0, 64, 182, 5));
            hud.xp_progress = hud.xp_progress.or_else(|| crop(0, 69, 182, 5));
        }
    }
    hud
}

/// Folhas de entidade: base + overlays compostos na ordem (lã,
/// tipo/profissão do aldeão, olhos emissivos). O modelo de caixas
/// (mob_model.rs) amostra retângulos UV destas folhas; sem pacote,
/// vale a folha procedural no mesmo layout.
fn sheet_specs() -> Vec<(crate::mob_model::EntitySheet, &'static str, &'static [&'static str])> {
    use crate::mob_model::EntitySheet as S;
    vec![
        (S::Pig, "entity/pig/pig", &[]),
        (S::Armadillo,"entity/armadillo",&[]),
        (S::Salmon,"entity/fish/salmon",&[]),
        (S::Pufferfish,"entity/fish/pufferfish",&[]),
        (S::TropicalA,"entity/fish/tropical_a",&[]),
        (S::TropicalB,"entity/fish/tropical_b",&[]),
        (S::WolfWild,"entity/wolf/wolf",&[]),
        (S::Slime,"entity/slime/slime",&[]),
        (S::MagmaCube,"entity/slime/magmacube",&[]),
        (S::WolfTame,"entity/wolf/wolf_tame",&[]),
        (S::WolfAngry,"entity/wolf/wolf_angry",&[]),
        (S::Cow, "entity/cow/cow", &[]),
        (S::MooshroomRed,"entity/cow/red_mooshroom",&[]),
        (S::MooshroomBrown,"entity/cow/brown_mooshroom",&[]),
        (S::Squid,"entity/squid/squid",&[]),
        (S::GlowSquid,"entity/squid/glow_squid",&[]),
        (S::Chicken, "entity/chicken/chicken", &[]),
        (S::Sheep, "entity/sheep/sheep", &[]),
        (S::SheepFur, "entity/sheep/sheep_fur", &[]),
        (S::Rabbit, "entity/rabbit/brown", &[]),
        (S::Zombie, "entity/zombie/zombie", &[]),
        (S::Husk,"entity/zombie/husk",&[]),
        (S::CaveSpider,"entity/spider/cave_spider",&[]),
        (S::StrayBody,"entity/skeleton/stray",&[]),
        (S::StrayClothing,"entity/skeleton/stray_overlay",&[]),
        (S::PigZombie, "entity/piglin/zombified_piglin", &[]),
        (S::Piglin, "entity/piglin/piglin", &[]),
        (S::PiglinBrute, "entity/piglin/piglin_brute", &[]),
        (S::Evoker, "entity/illager/evoker", &[]),
        (S::Vindicator, "entity/illager/vindicator", &[]),
        (S::Vex, "entity/illager/vex", &[]),
        (S::VillagerNone, "entity/villager/villager", &["entity/villager/type/plains"]),
        (S::VillagerFarmer, "entity/villager/villager", &["entity/villager/type/plains", "entity/villager/profession/farmer"]),
        (S::VillagerSmith, "entity/villager/villager", &["entity/villager/type/plains", "entity/villager/profession/toolsmith"]),
        (S::VillagerLibrarian, "entity/villager/villager", &["entity/villager/type/plains", "entity/villager/profession/librarian"]),
        (S::VillagerCleric, "entity/villager/villager", &["entity/villager/type/plains", "entity/villager/profession/cleric"]),
        (S::Golem, "entity/iron_golem/iron_golem", &[]),
        (S::Enderman, "entity/enderman/enderman", &["entity/enderman/enderman_eyes"]),
        (S::Spider, "entity/spider/spider", &["entity/spider_eyes"]),
        (S::Blaze, "entity/blaze", &[]),
        (S::Ghast, "entity/ghast/ghast", &[]),
        (S::WitherSkeleton, "entity/skeleton/wither_skeleton", &[]),
        (S::Skeleton, "entity/skeleton/skeleton", &[]),
        (S::Creeper, "entity/creeper/creeper", &[]),
        // Chefes: dragão com a folha de olhos composta por cima;
        // wither nas três variantes clássicas (mesmo layout).
        (S::Dragon, "entity/enderdragon/dragon", &["entity/enderdragon/dragon_eyes"]),
        (S::WitherBoss, "entity/wither/wither", &[]),
        (S::WitherArmor, "entity/wither/wither", &["entity/wither/wither_armor"]),
        (S::WitherInvulnerable, "entity/wither/wither_invulnerable", &[]),
        // Objetos-entidade (v7): cama/baú/cristal amostram a folha
        // de entidade, como no vanilla.
        (S::Bed, "entity/bed/red", &[]),
        (S::Chest, "entity/chest/normal", &[]),
        (S::EnderChest, "entity/chest/ender", &[]),
        (S::SignOak,"entity/signs/oak",&[]),
        (S::HangingSignOak,"entity/signs/hanging/oak",&[]),
        (S::ArmorStand,"entity/armorstand/wood",&[]),
        (S::Bee,"entity/bee/bee",&[]),
        (S::BeeNectar,"entity/bee/bee_nectar",&[]),
        (S::BeeAngry,"entity/bee/bee_angry",&[]),
        (S::BeeAngryNectar,"entity/bee/bee_angry_nectar",&[]),
        (S::EndCrystal, "entity/end_crystal/end_crystal", &[]),
    ]
}

fn split_witch_sheet(img:&Image)->Option<(Image,Image)>{
    if img.width==0||img.width.checked_mul(2)!=Some(img.height){return None;}
    Some((img.crop_frac([0.,0.,1.,0.5]).scaled_nearest(tex::TILE_SIZE,tex::TILE_SIZE),
        img.crop_frac([0.,0.5,1.,0.5]).scaled_nearest(tex::TILE_SIZE,tex::TILE_SIZE)))
}
fn load_sheets(
    source: &Source,
    warnings: &mut Vec<String>,
) -> HashMap<crate::mob_model::EntitySheet, Image> {
    let mut sheets = HashMap::new();
    // Witch is a 64x128 sheet, NOT an animated 64x64 strip.
    // Read once; split at exact source pixel boundary; preserve both halves.
    if let Ok(img)=source.read_image(&texture_rel("entity/witch")){
        if let Some((top,bottom))=split_witch_sheet(&img){
            sheets.insert(crate::mob_model::EntitySheet::WitchBody,top);
            sheets.insert(crate::mob_model::EntitySheet::WitchHat,bottom);
        }
    }
    for (sheet, base_path, overlays) in sheet_specs() {
        let base = match source.read_image(&texture_rel(base_path)).or_else(|error| {
            if !error.starts_with("ausente") {
                return Err(error);
            }
            match sheet {
                crate::mob_model::EntitySheet::Armadillo=>source.read_image(&texture_rel("entity/armadillo/armadillo")),
                crate::mob_model::EntitySheet::Cow => source.read_image(&texture_rel("entity/cow/temperate_cow")),
                crate::mob_model::EntitySheet::Chicken => source.read_image(&texture_rel("entity/chicken/temperate_chicken")),
                _ => Err(error),
            }
        }) {
            Ok(image) => image.first_frame(),
            Err(error) => {
                if !error.starts_with("ausente") {
                    warnings.push(error);
                }
                continue;
            }
        };
        let mut image = base;
        for overlay_path in overlays {
            let overlay_loaded = overlay_candidates(overlay_path)
                .iter()
                .find_map(|candidate| source.read_image(&texture_rel(candidate)).ok());
            if let Some(overlay) = overlay_loaded {
                let overlay = overlay.first_frame().scaled(image.width, image.height);
                image = image.composite(&overlay);
            }
        }
        if sheet == crate::mob_model::EntitySheet::Golem {
            // Folha 128×128 NÃO é reduzida para 64×64 (isso deformava
            // rosto/trepadeira — captura pós-v12): os retângulos
            // usados são reempacotados 1:1 na camada (mob_model).
            // Pacote em resolução maior/menor escala p/ 128 antes.
            let folha128 = image.scaled_nearest(128, 128);
            sheets.insert(
                sheet,
                Image {
                    width: tex::TILE_SIZE,
                    height: tex::TILE_SIZE,
                    rgba: crate::mob_model::repack_golem_sheet(&folha128.rgba),
                },
            );
        } else {
            sheets.insert(sheet, image.scaled_nearest(tex::TILE_SIZE, tex::TILE_SIZE));
        }
    }
    sheets
}

/// Ícone isométrico de bloco 16×16 a partir dos tiles reais
/// (lateral + topo), projeção clássica de inventário: topo em
/// losango, face esquerda clara (0,82), direita escura (0,62),
/// contorno escuro de 1px na silhueta. `height`: 1,0 cubo, 0,5
/// laje, -1 escada (degrau). Amostragem nearest: pixel art nítida
/// igual aos itens vanilla ao lado na grade.
fn iso_block_icon(side: &Image, top: &Image, height: f32) -> Image {
    let side = side.first_frame();
    let top = top.first_frame();
    let mut rgba = vec![0u8; 16 * 16 * 4];
    // Geometria do cubo em px do ícone (proporção vanilla):
    // losango do topo 14×7 centrado em (8, 4,5), faces de 7px de
    // altura, base em y=15 — sem cortar embaixo nem virar bolha.
    let h = if height < 0.0 { 1.0 } else { height.clamp(0.1, 1.0) };
    let face_h = 7.0 * h;
    let sample = |img: &Image, u: f32, v: f32, shade: f32| -> [u8; 4] {
        let x = ((u.clamp(0.0, 0.999)) * img.width as f32) as u32;
        let y = ((v.clamp(0.0, 0.999)) * img.height as f32) as u32;
        let p = img.pixel(x, y);
        [
            (p[0] as f32 * shade).min(255.0) as u8,
            (p[1] as f32 * shade).min(255.0) as u8,
            (p[2] as f32 * shade).min(255.0) as u8,
            p[3],
        ]
    };
    for py in 0..16i32 {
        for px in 0..16i32 {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            // Coordenadas do topo: u ao longo do eixo direito,
            // v ao longo do esquerdo (losango 14×7 centrado 8,4,5).
            let tu = (fx - 8.0) / 14.0 + (fy - 4.5) / 7.0 + 0.5;
            let tv = (8.0 - fx) / 14.0 + (fy - 4.5) / 7.0 + 0.5;
            let in_top = (0.0..=1.0).contains(&tu) && (0.0..=1.0).contains(&tv);
            // Escada: metade direita do topo rebaixada (degrau) —
            // o losango da metade da frente desce 3,5px.
            let stair_top = height < 0.0 && fx >= 8.0 && {
                let su = (fx - 8.0) / 14.0 + (fy - 8.0) / 7.0 + 0.5;
                let sv = (8.0 - fx) / 14.0 + (fy - 8.0) / 7.0 + 0.5;
                (0.0..=1.0).contains(&su) && (0.0..=1.0).contains(&sv) && su > 0.5
            };
            let px_color = if in_top && !(height < 0.0 && fx >= 8.0 && tu > 0.5) {
                Some(sample(&top, tu, tv, 1.0))
            } else if stair_top {
                let su = (fx - 8.0) / 14.0 + (fy - 8.0) / 7.0 + 0.5;
                let sv = (8.0 - fx) / 14.0 + (fy - 8.0) / 7.0 + 0.5;
                Some(sample(&top, su, sv, 0.92))
            } else if (1.0..8.0).contains(&fx) {
                // Face esquerda: topo inclinado de (1,4,5) a (8,8).
                let top_y = 4.5 + (fx - 1.0) * 0.5;
                let v = (fy - top_y) / face_h;
                if (0.0..1.0).contains(&v) {
                    Some(sample(&side, (fx - 1.0) / 7.0, v * h + (1.0 - h), 0.78))
                } else {
                    None
                }
            } else if (8.0..15.0).contains(&fx) {
                // Escada: metade direita rebaixada (face começa
                // 3,5px abaixo, sob o degrau).
                let top_y = 8.0 - (fx - 8.0) * 0.5
                    + if height < 0.0 { 3.5 } else { 0.0 };
                let v = (fy - top_y) / face_h;
                if (0.0..1.0).contains(&v) {
                    Some(sample(&side, (fx - 8.0) / 7.0, v * h + (1.0 - h), 0.54))
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(color) = px_color {
                if color[3] > 0 {
                    let o = ((py * 16 + px) * 4) as usize;
                    rgba[o..o + 4].copy_from_slice(&color);
                }
            }
        }
    }
    // Sem contorno: em 16px ele arredondava o cubo (virando
    // bolha); o sombreamento das faces define a silhueta, igual
    // ao ícone de bloco do vanilla.
    Image { width: 16, height: 16, rgba }
}

/// Projeção ortográfica do cubo (30°/225°, escala 0,625 no slot).
/// A miniatura antiga continua exclusiva da barra e das outras telas.
fn java_inventory_cube(side: &Image, top: &Image) -> Image {
    let rotate = |[x,y,z]: [f32;3]| -> [f32;2] {
        let r = std::f32::consts::FRAC_1_SQRT_2;
        let px = -(x+z)*r;
        let depth = (x-z)*r;
        let py = y*0.866_025_4 - depth*0.5;
        [8. + 10.*px, 8. - 10.*py]
    };
    let faces = [
        ([0.5,0.5,0.5], [0.5,0.5,-0.5], [0.5,-0.5,0.5], side, 0.76),
        ([0.5,0.5,-0.5], [-0.5,0.5,-0.5], [0.5,-0.5,-0.5], side, 0.58),
        ([-0.5,0.5,-0.5], [0.5,0.5,-0.5], [-0.5,0.5,0.5], top, 1.),
    ];
    let mut rgba = vec![0; 16*16*4];
    for (origin, right, down, source, light) in faces {
        let [ox,oy] = rotate(origin);
        let [ax,ay] = rotate(right);
        let [bx,by] = rotate(down);
        let (ax,ay,bx,by) = (ax-ox,ay-oy,bx-ox,by-oy);
        let det = ax*by-ay*bx;
        for y in 0..16 {
            for x in 0..16 {
                let (px,py) = (x as f32+0.5-ox,y as f32+0.5-oy);
                let (u,v) = ((px*by-py*bx)/det,(py*ax-px*ay)/det);
                if !(0. ..=1.).contains(&u) || !(0. ..=1.).contains(&v) { continue; }
                let mut c = source.pixel((u*source.width as f32) as u32,(v*source.height as f32) as u32);
                for rgb in &mut c[..3] { *rgb = (f32::from(*rgb)*light).round() as u8; }
                let i = ((y*16+x)*4) as usize;
                rgba[i..i+4].copy_from_slice(&c);
            }
        }
    }
    Image { width:16, height:16, rgba }
}

/// Ícone do baú composto da folha de entidade: frente da tampa
/// (14×5) sobre frente do corpo (14×10), fecho no centro.
fn chest_icon(sheet: &Image) -> Image {
    let lid = sheet.crop_frac([14.0 / 64.0, 14.0 / 64.0, 14.0 / 64.0, 5.0 / 64.0]);
    let body = sheet.crop_frac([14.0 / 64.0, 33.0 / 64.0, 14.0 / 64.0, 10.0 / 64.0]);
    let latch = sheet.crop_frac([1.0 / 64.0, 1.0 / 64.0, 2.0 / 64.0, 4.0 / 64.0]);
    let mut rgba = vec![0u8; 16 * 16 * 4];
    let mut blit = |img: &Image, dx: i32, dy: i32, w: i32, h: i32| {
        for y in 0..h {
            for x in 0..w {
                let sx = (x as u32 * img.width / w as u32).min(img.width - 1);
                let sy = (y as u32 * img.height / h as u32).min(img.height - 1);
                let p = img.pixel(sx, sy);
                if p[3] == 0 {
                    continue;
                }
                let (tx, ty) = (dx + x, dy + y);
                if (0..16).contains(&tx) && (0..16).contains(&ty) {
                    let o = ((ty * 16 + tx) * 4) as usize;
                    rgba[o..o + 4].copy_from_slice(&p);
                }
            }
        }
    };
    blit(&lid, 1, 1, 14, 5);
    blit(&body, 1, 6, 14, 9);
    blit(&latch, 7, 4, 2, 4);
    Image { width: 16, height: 16, rgba }
}

/// Carrega e decodifica o pacote de `path` (.jar/.zip ou pasta).
/// Erro só se a fonte nem abrir; textura faltante vira fallback
/// procedural e entra no relatório, nunca derruba o jogo.
// Only the already selected/decoded pack can authorize a Panda fallback.
// Never assume a failed decode or truncated ZIP means absence.
#[cfg(feature="visual-approved-native-rigs")]
fn panda_entry_absent(source:&Source,rel:&str)->Option<bool>{
    match source {
        Source::Folder(roots)=>{
            if roots.is_empty(){return None;}
            let suffix=rel.strip_prefix("assets/minecraft/textures/")?;
            let aliases=[rel.to_string(),format!("minecraft/textures/{suffix}"),format!("textures/{suffix}"),suffix.to_string()];
            for root in roots{
                // A known root may be missing an alias, but an unreadable
                // or symlinked directory cannot prove absence.
                match root.symlink_metadata(){
                    Ok(m) if m.file_type().is_dir()=>{},
                    Err(e) if e.kind()==std::io::ErrorKind::NotFound=>continue,
                    _=>return None,
                }
                for alias in &aliases {
                    // Walk metadata only along the same four native paths.
                    // A symlink or non-directory intermediate path is
                    // ambiguous rather than a positive missing-file result.
                    let mut p=root.clone();
                    let components:Vec<_>=Path::new(alias).components().collect();
                    for(i,c)in components.iter().enumerate(){
                        p.push(c.as_os_str());
                        match p.symlink_metadata(){
                            Ok(m) if i+1==components.len()=>{let _=m;return Some(false);},
                            Ok(m) if m.file_type().is_dir()=>{},
                            Ok(_)=>return None,
                            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>break,
                            Err(_)=>return None,
                        }
                    }
                }
            }
            Some(true)
        },
        Source::Zip{bytes,entries}=>{
            if entries.contains_key(rel){return Some(false);}
            // The existing index may skip invalid entries. Validate the
            // complete central directory in the already owned memory,
            // conservatively treating any matching suffix as present.
            let tail=bytes.len().min(65_557);
            let end=(bytes.len().checked_sub(tail)?..=bytes.len().checked_sub(22)?).rev()
                .find(|&p|read_u32(bytes,p)==Some(0x0605_4b50))?;
            if read_u16(bytes,end+4)?!=0||read_u16(bytes,end+6)?!=0{return None;}
            let count=read_u16(bytes,end+10)?;
            if count==u16::MAX||read_u16(bytes,end+8)?!=count{return None;}
            if end.checked_add(22)?.checked_add(read_u16(bytes,end+20)? as usize)?!=bytes.len(){return None;}
            let size=read_u32(bytes,end+12)? as usize;
            let mut pos=read_u32(bytes,end+16)? as usize;
            if pos.checked_add(size)?!=end{return None;}
            let suffix=rel.strip_prefix("assets/minecraft/textures/")?.to_ascii_lowercase();
            for _ in 0..count{
                if read_u32(bytes,pos)!=Some(0x0201_4b50){return None;}
                let n=read_u16(bytes,pos+28)? as usize;let x=read_u16(bytes,pos+30)? as usize;let c=read_u16(bytes,pos+32)? as usize;
                let start=pos.checked_add(46)?;let stop=start.checked_add(n)?;
                let name=std::str::from_utf8(bytes.get(start..stop)?).ok()?.replace('\\',"/").to_ascii_lowercase();
                if name.ends_with(&suffix){return Some(false);}
                pos=stop.checked_add(x)?.checked_add(c)?;
                if pos>end{return None;}
            }
            (pos==end).then_some(true)
        }
    }
}
#[cfg(feature="visual-approved-native-rigs")]
fn panda_pack_authority(source:&Source,tiles:&HashMap<u16,Image>)->[Option<bool>;2]{
    [
        (tex::TILE_PANDA_CORPO,tex::TILE_PANDA_ROSTO,"assets/minecraft/textures/entity/panda/panda.png"),
        (tex::TILE_PANDA_MARROM_CORPO,tex::TILE_PANDA_MARROM_ROSTO,"assets/minecraft/textures/entity/panda/brown_panda.png")
    ].map(|(body,face,path)|{
        if tiles.contains_key(&body)||tiles.contains_key(&face){Some(true)}
        else if panda_entry_absent(source,path)==Some(true){Some(false)}
        else{None}
    })
}

pub fn load_from_path(path: &Path) -> Result<TexturePack, String> {
    let source = Source::open(path)?;
    let mut report = PackReport {
        source: path.display().to_string(),
        tiles_mapped: TILE_SPECS.iter().filter(|s|s.tile!=tex::TILE_REDSTONE_BLOCK||crate::block::qa_redstone_block_enabled()).count() + POTION_TINTS.len() * 2 + 1,
        items_mapped: ITEM_ICON_SPECS.iter().filter(|s|s.name!="bloco de redstone"||crate::block::qa_redstone_block_enabled()).count(),
        ..Default::default()
    };
    let mut tiles: HashMap<u16, Image> = HashMap::new();
    for spec in TILE_SPECS {
        if spec.tile==tex::TILE_REDSTONE_BLOCK&&!crate::block::qa_redstone_block_enabled(){continue;}
        match build_spec_image(&source, spec.paths, spec.tint, spec.overlay, spec.crop, &mut report.warnings) {
            Some(image) => {
                tiles.insert(spec.tile, image.scaled(tex::TILE_SIZE, tex::TILE_SIZE));
            }
            None => report.tiles_missing.push(spec.paths[0].to_string()),
        }
    }
    #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
    if crate::stonecutter_station_qa::active(){
        for (tile,name) in crate::stonecutter_station_qa::TILES {
            report.tiles_mapped+=1;
            match build_spec_image(&source,&[name],None,None,None,&mut report.warnings){
                Some(image)=>{tiles.insert(tile,image.scaled(tex::TILE_SIZE,tex::TILE_SIZE));}
                None=>report.tiles_missing.push(name.into()),
            }
        }
    }
    #[cfg(feature="qa-stonecutter-native")]
    for (tile,name) in crate::stonecutter_native::TILES {
        report.tiles_mapped+=1;
        match build_spec_image(&source,&[name],None,None,None,&mut report.warnings){
            Some(image)=>{tiles.insert(tile,image.scaled(tex::TILE_SIZE,tex::TILE_SIZE));}
            None=>report.tiles_missing.push(name.into()),
        }
    }
    #[cfg(feature="qa-hay-native")]
    {
        let name="block/hay_block_top";report.tiles_mapped+=1;
        match build_spec_image(&source,&[name],None,None,None,&mut report.warnings){
            Some(image)=>{tiles.insert(crate::hay_native::TOP,image.scaled(tex::TILE_SIZE,tex::TILE_SIZE));}
            None=>report.tiles_missing.push(name.into()),
        }
    }
    #[cfg(feature="qa-mycelium-native")]
    for (tile,name) in crate::mycelium_native::TILES{
        report.tiles_mapped+=1;
        match build_spec_image(&source,&[name],None,None,None,&mut report.warnings){
            Some(image)=>{tiles.insert(tile,image.scaled(tex::TILE_SIZE,tex::TILE_SIZE));}
            None=>report.tiles_missing.push(name.into()),
        }
    }
    // Portal do End: a spec genérica mapeia `entity/end_portal`
    // direto no tile, mas essa folha é só uma camada do starfield
    // (ver `compose_end_portal_tile`). Se ela existe no pacote, o
    // tile vira a composição das 15 camadas sobre o `end_sky`.
    // Pacote só com `block/end_portal` (textura de bloco de resource
    // pack) mantém o mapeamento genérico.
    if let Ok(stars) = source.read_image(&texture_rel("entity/end_portal")) {
        let sky = source
            .read_image(&texture_rel("environment/end_sky"))
            .ok()
            .map(|image| image.first_frame());
        tiles.insert(
            tex::TILE_FINAL_PORTAL,
            compose_end_portal_tile(&stars.first_frame(), sky.as_ref()),
        );
        report.tiles_missing.retain(|path| path != "entity/end_portal");
    }
    #[cfg(feature="qa-masmorra")]
    for (i,path) in crate::masmorra::CAMINHOS.into_iter().enumerate(){
        report.tiles_mapped+=1;
        if let Some(image)=build_spec_image(&source,&[path],None,None,None,&mut report.warnings){
            tiles.insert(crate::masmorra::tile(i as u16),image.scaled(tex::TILE_SIZE,tex::TILE_SIZE));
        }else{report.tiles_missing.push(path.to_string());}
    }
    #[cfg(feature="qa-tridente")]
    {
        report.tiles_mapped+=1;
        if let Some(image)=build_spec_image(&source,&[crate::tridente::CAMINHO],None,None,None,&mut report.warnings){
            tiles.insert(crate::tridente::tile(),image.scaled(tex::TILE_SIZE,tex::TILE_SIZE));
        }else{report.tiles_missing.push(crate::tridente::CAMINHO.to_string());}
    }
    for (tile, path) in [
        (tex::TILE_WATER_STILL_BASE, "block/water_still"),
        (tex::TILE_WATER_FLOW_BASE, "block/water_flow"),
    ] {
        if let Ok(image) = source.read_image(&texture_rel(path)) {
            if let Some(frames) = water_frames(&image) {
                tiles.extend((tile..).zip(frames));
            } else {
                report.warnings.push(format!("formato de animação de água não reconhecido: {path}"));
            }
        }
    }
    // Poções: garrafa + overlay tingido por tipo (beber/arremessável).
    for (index, tint) in POTION_TINTS.iter().enumerate() {
        for (base_tile, bottle, overlay) in [
            (tex::TILE_POTION_BASE, "item/potion", "item/potion_overlay"),
            (tex::TILE_SPLASH_POTION_BASE, "item/splash_potion", "item/potion_overlay"),
        ] {
            let tile = base_tile + index as u16;
            match build_spec_image(&source, &[bottle], Some(*tint), Some(overlay), None, &mut report.warnings) {
                Some(image) => {
                    tiles.insert(tile, image.scaled(tex::TILE_SIZE, tex::TILE_SIZE));
                }
                None => report.tiles_missing.push(bottle.to_string()),
            }
        }
    }
    // Sprite localizado, fora dos tiles de bloco e das variantes.
    if let Some(heart) = build_spec_image(
        &source, &["particle/heart"], None, None, None, &mut report.warnings,
    ) {
        tiles.insert(tex::TILE_HEART_PARTICLE, heart.scaled_nearest(tex::TILE_SIZE, tex::TILE_SIZE));
    }
    // note.json Java 1.21.1 aponta para minecraft:note.
    if let Some(note) = build_spec_image(&source, &["particle/note"], None, None, None, &mut report.warnings) {
        tiles.insert(tex::TILE_NOTE_PARTICLE,note.scaled_nearest(tex::TILE_SIZE,tex::TILE_SIZE));
    }
    if let Some(arrow) = build_spec_image(
        &source, &["item/arrow"], None, None, None, &mut report.warnings,
    ) {
        tiles.insert(tex::TILE_ARROW, arrow.scaled_nearest(tex::TILE_SIZE, tex::TILE_SIZE));
    }
    if let Some(meal) = build_spec_image(
        &source, &["item/bone_meal"], None, None, None, &mut report.warnings,
    ) {
        tiles.insert(tex::TILE_BONE_MEAL, meal.scaled_nearest(tex::TILE_SIZE, tex::TILE_SIZE));
    }
    if let Some(bow) = build_spec_image(
        &source, &["item/bow"], None, None, None, &mut report.warnings,
    ) {
        tiles.insert(tex::TILE_BOW, bow.scaled_nearest(tex::TILE_SIZE, tex::TILE_SIZE));
    }
    for &(tile, path) in EXTRA_EXACT_TILES {
        if let Some(image) = build_spec_image(&source, &[path], None, None, None, &mut report.warnings) {
            tiles.insert(tile, image.scaled_nearest(tex::TILE_SIZE, tex::TILE_SIZE));
        }
    }
    // Pacote incompleto: mantém o material antigo na lateral se o
    // topo local existe. Mesma imagem para o atlas e o bake do menu.
    if !tiles.contains_key(&tex::TILE_SMOOTH_STONE_SLAB_SIDE) {
        if let Some(top) = tiles.get(&tex::TILE_SMOOTH_STONE).cloned() {
            tiles.insert(tex::TILE_SMOOTH_STONE_SLAB_SIDE,top);
        }
    }
    for (exact, fallback) in [(tex::TILE_SMOKER_FRONT, tex::TILE_SMOKER_SIDE),
        (tex::TILE_SMOKER_BOTTOM, tex::TILE_SMOKER_TOP)]
    {
        if !tiles.contains_key(&exact) {
            if let Some(image) = tiles.get(&fallback).cloned() {
                tiles.insert(exact, image);
            }
        }
    }
    if let Some(image) = build_spec_image(&source, &["block/dark_oak_leaves"],
        Some(TINT_FOLIAGE), None, None, &mut report.warnings)
    {
        tiles.insert(tex::TILE_DARK_OAK_LEAVES, image.scaled_nearest(tex::TILE_SIZE, tex::TILE_SIZE));
    }
    if let Some(image) = build_spec_image(&source,&["block/pumpkin_stem"],Some(TINT_FOLIAGE),None,None,&mut report.warnings) {
        let image=image.scaled_nearest(tex::TILE_SIZE,tex::TILE_SIZE);
        for tile in tex::TILE_PUMPKIN_STEM_0..=tex::TILE_PUMPKIN_STEM_LAST {
            tiles.insert(tile,image.clone());
        }
    }
    // As folhas Java começam com a agulha para baixo; a nossa
    // começa para cima. Carregue a série inteira ou preserve o
    // fallback inteiro (um pack parcial não mistura dois estilos).
    let imported_compass = (0..crate::compass::FRAMES).map(|frame| {
        let index = (frame + crate::compass::FRAMES / 2) % crate::compass::FRAMES;
        let path = format!("item/compass_{index:02}");
        build_spec_image(&source, &[&path], None, None, None, &mut report.warnings)
    }).collect::<Option<Vec<_>>>();
    let mut compass_hud = Vec::new();
    if let Some(series) = imported_compass {
        compass_hud.reserve(series.len());
        for (frame, image) in series.into_iter().enumerate() {
            compass_hud.push(HudSpriteMesh::bake(&image.scaled_nearest(16,16)));
            tiles.insert(crate::compass::tile(frame as u8), image.scaled_nearest(tex::TILE_SIZE, tex::TILE_SIZE));
        }
    }
    let mut paintings=crate::vanilla_data::painting_catalog_from_local(path).unwrap_or_default();
    for (i,image) in paintings.images.drain(..).enumerate(){tiles.insert(tex::TILE_PAINTING_FIRST+i as u16,image);}
    if let Some(image)=paintings.back.take(){tiles.insert(tex::TILE_PAINTING_BACK,image);}
    report.tiles_loaded = tiles.len();

    let mut item_icons: HashMap<&'static str, Image> = HashMap::new();
    #[cfg(feature="qa-recovery-compass-runtime")]
    let mut recovery_hud=Vec::new();
    #[cfg(feature="qa-recovery-compass-runtime")]
    if crate::recovery_qa::active(){
        use crate::recovery_qa as qa;
        let frames=(0..32u8).map(|frame|{
            let index=(frame+16)%32;
            let path=format!("item/recovery_compass_{index:02}");
            build_spec_image(&source,&[&path],None,None,None,&mut report.warnings)
        }).collect::<Option<Vec<_>>>();
        let echo=build_spec_image(&source,&["item/echo_shard"],None,None,None,&mut report.warnings);
        if let (Some(frames),Some(echo))=(frames,echo){
            if frames.iter().all(|im|(im.width,im.height)==(16,16))&&(echo.width,echo.height)==(16,16){
                let mut pages=std::array::from_fn::<_,4,_>(|_|Image{width:64,height:64,rgba:vec![0;64*64*4]});
                for (frame,image) in frames.into_iter().enumerate(){
                    let (tile,x,y)=qa::frame_cell(frame as u8);
                    let page=&mut pages[usize::from(tile-qa::compass_tile(0))];
                    for dy in 0..20u32{for dx in 0..20u32{
                        let pixel=image.pixel((dx as i32-2).clamp(0,15)as u32,(dy as i32-2).clamp(0,15)as u32);
                        let i=(((y+dy-2)*64+x+dx-2)*4)as usize;
                        page.rgba[i..i+4].copy_from_slice(&pixel);
                    }}
                    if frame==0{item_icons.insert(qa::COMPASS_NAME,image.clone());}
                    recovery_hud.push(HudSpriteMesh::bake(&image));
                }
                for (i,page) in pages.into_iter().enumerate(){tiles.insert(qa::compass_tile(0)+i as u16,page);}
                tiles.insert(qa::echo_tile(),echo.scaled_nearest(tex::TILE_SIZE,tex::TILE_SIZE));
                item_icons.insert(qa::ECHO_NAME,echo);
            }
        }
    }
    #[cfg(feature="qa-recovery-native-items")]
    let (native_recovery_hud,native_echo_hud)=if crate::recovery_native::enabled(){
        use crate::recovery_native as n;
        // Procedural recovery pages already exist in generate_atlas().
        // Only replace a page if at least one valid local sprite contributed
        // to it. Missing frames in an imported page retain exact fallback.
        let mut imported=[false;5];
        let frames:[Image;32]=std::array::from_fn(|f|{
            let path=format!("item/recovery_compass_{:02}",(f+16)%32);
            if let Some(image)=build_spec_image(&source,&[&path],None,None,None,&mut report.warnings).filter(|i|i.width==16&&i.height==16){
                let(tile,_,_)=n::frame_cell(f as u8);imported[usize::from(tile-n::START)]=true;image
            }else{n::compass_image(f as u8)}
        });
        let echo=if let Some(image)=build_spec_image(&source,&["item/echo_shard"],None,None,None,&mut report.warnings).filter(|i|i.width==16&&i.height==16){
            imported[4]=true;image
        }else{n::echo_image()};
        if imported.iter().any(|v|*v){
            for (i,page) in n::pages(&frames,&echo).into_iter().enumerate(){
                if imported[i]&&tiles.insert(n::START+i as u16,page).is_none(){report.tiles_loaded+=1;}
            }
        }
        let echo_hud=HudSpriteMesh::bake(&echo);
        item_icons.insert(n::COMPASS_NAME,frames[0].clone());item_icons.insert(n::ECHO_NAME,echo);
        (frames.iter().map(HudSpriteMesh::bake).collect(),Some(echo_hud))
    }else{(Vec::new(),None)};
    let mut lingering_local:HashMap<u16,Image>=HashMap::new();
    if let (Ok(overlay),Ok(base))=(source.read_image(&texture_rel("item/potion_overlay")),source.read_image(&texture_rel("item/lingering_potion"))){
        let overlay=overlay.first_frame();let base=base.first_frame().scaled(overlay.width,overlay.height);
        for id in crate::lingering::ids(){
            let d=crate::lingering::definition(id).unwrap();let name=crate::lingering::name(id).unwrap();
            let tile=tex::TILE_LINGERING_FIRST+crate::tipped_arrow::color_index(d.kind).unwrap();
            let image=lingering_local.entry(tile).or_insert_with(||overlay.tinted(crate::tipped_arrow::color(d.kind).unwrap()).composite(&base));
            tiles.entry(tile).or_insert_with(||image.scaled_nearest(tex::TILE_SIZE,tex::TILE_SIZE));
            item_icons.insert(name,image.scaled(16,16));
        }
    }
    let particle_frames:Option<Vec<_>>=(0..8).map(|i|source.read_image(&texture_rel(&format!("particle/effect_{}",7-i))).ok().map(|img|img.first_frame().scaled_nearest(tex::TILE_SIZE,tex::TILE_SIZE))).collect();
    if let Some(frames)=particle_frames{for (i,img) in frames.into_iter().enumerate(){tiles.insert(tex::TILE_LINGERING_PARTICLE_FIRST+i as u16,img);}}
    // Java item model: layer0 tinted head, then uncolored layer1 base.
    // Compose each distinct effect color once, not once per frame.
    let mut tipped_local:HashMap<u16,Image>=HashMap::new();
    if let (Ok(head),Ok(base))=(source.read_image(&texture_rel("item/tipped_arrow_head")),source.read_image(&texture_rel("item/tipped_arrow_base"))){
        let head=head.first_frame();let base=base.first_frame().scaled(head.width,head.height);
        for d in crate::tipped_arrow::DEFS{
            if d.kind.is_instant(){continue;}
            let tile=tex::TILE_TIPPED_ARROW_FIRST+crate::tipped_arrow::color_index(d.kind).unwrap();
            let image=tipped_local.entry(tile).or_insert_with(||head.tinted(crate::tipped_arrow::color(d.kind).unwrap()).composite(&base));
            tiles.entry(tile).or_insert_with(||image.scaled_nearest(tex::TILE_SIZE,tex::TILE_SIZE));
            item_icons.insert(d.name,image.scaled(16,16));
        }
    }

    #[cfg(feature="qa-spawn-egg-catalog")]
    let mut spawn_egg_local:HashMap<crate::item::ItemId,Image>=HashMap::new();
    #[cfg(feature="qa-spawn-egg-catalog")]
    if let (Ok(base),Ok(overlay))=(source.read_image(&texture_rel("item/spawn_egg")),source.read_image(&texture_rel("item/spawn_egg_overlay"))){
        let base=base.first_frame();let overlay=overlay.first_frame().scaled_nearest(base.width,base.height);
        for egg in crate::spawn_egg::catalog(){
            let image=base.tinted(egg.color(0)).composite(&overlay.tinted(egg.color(1))).scaled_nearest(16,16);
            item_icons.insert(egg.name,image.clone());spawn_egg_local.insert(egg.item,image);
        }
    }
    let mut inventory_cubes = HashMap::new();
    for spec in ITEM_ICON_SPECS {
        if spec.name=="bloco de redstone"&&!crate::block::qa_redstone_block_enabled(){continue;}
        if let Some(image) =
            build_spec_image(&source, spec.paths, spec.tint, spec.overlay, spec.crop, &mut report.warnings)
        {
            // 16×16 fixo: teto de vértices do HUD sob controle mesmo
            // com resource pack de alta resolução. Bloco com topo
            // vira cubo isométrico (topo + 2 faces sombreadas).
            let icon = match spec.iso_top {
                Some(top_path) => {
                    let top = build_spec_image(
                        &source,
                        &[top_path],
                        spec.tint,
                        None,
                        None,
                        &mut report.warnings,
                    )
                    .unwrap_or_else(|| image.clone());
                    if spec.iso_height == 1.0
                        && image.rgba.chunks_exact(4).all(|p| p[3] == 255)
                        && top.rgba.chunks_exact(4).all(|p| p[3] == 255)
                    {
                        inventory_cubes.insert(spec.name, java_inventory_cube(&image, &top));
                    }
                    iso_block_icon(&image, &top, spec.iso_height)
                }
                None => image.scaled(16, 16),
            };
            item_icons.insert(spec.name, icon);
        }
    }
    #[cfg(feature="qa-mycelium-native")]
    {
        // This real block has no flat item texture in a texture-only
        // pack. Use its actual dry side and top, not the generic cube.
        // Do not tint the source or use the snowy side for inventory.
        let m=crate::mycelium_native::NAME;
        if let (Some(side),Some(top))=(tiles.get(&crate::mycelium_native::SIDE),tiles.get(&crate::mycelium_native::TOP)){
            if side.rgba.chunks_exact(4).all(|p|p[3]==255)&&top.rgba.chunks_exact(4).all(|p|p[3]==255){
                inventory_cubes.insert(m,java_inventory_cube(side,top));
            }
            item_icons.insert(m,iso_block_icon(side,top,1.0));
        }
    }
    // Baú e cama não têm item/ no pacote dele (cama é entidade;
    // `item/red_bed` não existe no textures.zip): compõe o ícone
    // da folha de entidade — frente do baú com tampa+fecho, topo
    // da cabeceira com travesseiro+cobertor.
    if !item_icons.contains_key("bau") {
        if let Ok(sheet) = source.read_image(&texture_rel("entity/chest/normal")) {
            item_icons.insert("bau", chest_icon(&sheet.first_frame()));
        }
    }
    if !item_icons.contains_key("cama") {
        if let Ok(sheet) = source.read_image(&texture_rel("entity/bed/red")) {
            let sheet = sheet.first_frame();
            let head_top = sheet.crop_frac([6.0 / 64.0, 6.0 / 64.0, 16.0 / 64.0, 16.0 / 64.0]);
            item_icons.insert("cama", head_top.scaled(16, 16));
        }
    }
    report.items_mapped = ITEM_ICON_SPECS.len() + 2 + crate::tipped_arrow::DEFS.iter().filter(|d|!d.kind.is_instant()).count(); // baús compostos e pontas
    let mut drop_icons:Vec<_> = DROP_ITEM_ASSETS.iter().filter_map(|&(id, path)| {
        let img = source.read_image(&texture_rel(path)).ok()?.first_frame();
        if id == crate::item::ITEM_SHULKER_BOX && (img.width != img.height || img.width < 64) {
            return None;
        }
        img.rgba.chunks_exact(4).any(|px| px[3] >= 128).then_some((id, img))
    }).collect();

    for (i,d) in crate::tipped_arrow::DEFS.iter().enumerate(){
        if d.kind.is_instant(){continue;}
        let tile=tex::TILE_TIPPED_ARROW_FIRST+crate::tipped_arrow::color_index(d.kind).unwrap();
        if let Some(img)=tipped_local.get(&tile){drop_icons.push((crate::item::ItemId(crate::tipped_arrow::FIRST+i as u16),img.clone()));}
    }
    for id in crate::lingering::ids(){
        let d=crate::lingering::definition(id).unwrap();let tile=tex::TILE_LINGERING_FIRST+crate::tipped_arrow::color_index(d.kind).unwrap();
        if let Some(img)=lingering_local.get(&tile){drop_icons.push((id,img.clone()));}
    }
    let mut hud = load_hud_sprites(&source, &mut report.warnings);
    if hud.inventory_panel.is_some() || hud.creative_personal_panel.is_some() { hud.inventory_portrait = portrait::load(&source); }
    report.hud_loaded = hud.loaded_names();
    // O Criativo não depende do painel do inventário pessoal. Um pacote
    // parcial pode ter modelos válidos mesmo sem essa imagem da interface.
    let mut baked = inventory_models::bake(&source, &tiles);
    report.inventory_models_missing = baked.missing;
    let mut inventory_models = baked.icons;
    let registry = crate::item::ItemRegistry::new();
    // Todas as variantes usam o frasco e a camada tingida já carregados
    // da fonte local. Não tocar a configuração antiga da barra rápida.
    let has_potion_overlay = source.read_image(&texture_rel("item/potion_overlay")).is_ok();
    for id in registry.ids().filter(|id| has_potion_overlay && crate::alchemy::is_potion(*id)) {
        let Some(def) = registry.get(id) else { continue; };
        if !inventory_models.contains_key(def.name) {
            if let Some(sprite) = tiles.get(&def.tile)
                .and_then(|img| inventory_models::finish(img.scaled_nearest(16,16)))
            {
                inventory_models.insert(def.name, sprite);
            }
        }
    }
    for &(name, path) in MENU_FLAT_ICONS {
        if let Some(image) = build_spec_image(&source, &[path], None, None, None, &mut report.warnings) {
            let inventory = HudSpriteMesh::bake(&image.scaled(16, 16));
            if !inventory.rects.is_empty() {
                let sprite = inventory_models::InventoryModelSprite { inventory,dense_grid:None,atlas_image:None,atlas_uv:None };
                if baked.placement.remove(name) {
                    inventory_models.insert(name,sprite);
                } else {
                    inventory_models.entry(name).or_insert(sprite);
                }
            }
        }
    }
    for d in crate::tipped_arrow::DEFS{
        if d.kind.is_instant(){continue;}
        let tile=tex::TILE_TIPPED_ARROW_FIRST+crate::tipped_arrow::color_index(d.kind).unwrap();
        if let Some(mut sprite)=tipped_local.get(&tile).and_then(|img|inventory_models::finish(img.scaled_nearest(16,16))){
            // New menus use their own baked sparse mesh, preserving every
            // pre-existing packed atlas UV/capacity.
            sprite.atlas_image=None;sprite.atlas_uv=None;
            inventory_models.insert(d.name,sprite);
        }
    }
    for id in crate::lingering::ids(){
        let d=crate::lingering::definition(id).unwrap();let name=crate::lingering::name(id).unwrap();
        let tile=tex::TILE_LINGERING_FIRST+crate::tipped_arrow::color_index(d.kind).unwrap();
        if let Some(mut sprite)=lingering_local.get(&tile).and_then(|img|inventory_models::finish(img.scaled_nearest(16,16))){
            sprite.atlas_image=None;sprite.atlas_uv=None;inventory_models.insert(name,sprite);
        }
    }
    #[cfg(feature="qa-spawn-egg-catalog")]
    for egg in crate::spawn_egg::catalog(){
        if let Some(mut sprite)=spawn_egg_local.get(&egg.item).and_then(|img|inventory_models::finish(img.clone())){
            // Do not change the already approved packed atlas UVs.
            sprite.atlas_image=None;sprite.atlas_uv=None;inventory_models.insert(egg.name,sprite);
        }
        if let Some(image)=spawn_egg_local.get(&egg.item){drop_icons.push((egg.item,image.clone()));}
    }
    #[cfg(feature="qa-mycelium-native")]
    {
        let name=crate::mycelium_native::NAME;
        if !inventory_models.contains_key(name){
            if let Some(sprite)=inventory_cubes.get(name).and_then(|im|inventory_models::finish(im.clone())){
                inventory_models.insert(name,sprite);
            }
        }
        // New local model uses its existing cached pixel geometry,
        // including source JSON when present, without repacking old UVs.
        if let Some(sprite)=inventory_models.get_mut(name){sprite.atlas_image=None;sprite.atlas_uv=None;}
    }
    let menu_icon_atlas = pack_menu_icon_atlas(&mut inventory_models);
    report.inventory_placement_icons = baked.placement.len();
    report.inventory_models_loaded = inventory_models.len() - report.inventory_placement_icons;

    let sheets = load_sheets(&source, &mut report.warnings);
    #[cfg(not(feature="qa-wolf-entity-atlas"))]
    if let Some(base)=sheets.get(&crate::mob_model::EntitySheet::WolfTame){
        // Transparent collar sheet from the local installation, never bundled.
        // Compose all 16 colors once. No overlay geometry or per-frame conversion.
        let mask=source.read_image(&texture_rel("entity/wolf/wolf_collar")).ok()
            .map(|image|image.first_frame().scaled_nearest(tex::TILE_SIZE,tex::TILE_SIZE));
        if mask.is_none(){report.warnings.push("máscara local da coleira do lobo ausente".into());}
        for color in crate::dye_palette::DyeColor::ALL{
            let image=mask.as_ref().map_or_else(||base.clone(),|mask|base.composite(&mask.tinted(color.art().rgb)));
            tiles.insert(tex::wolf_collar_tile(color),image);
        }
    }
    if let Some(ender) = sheets.get(&crate::mob_model::EntitySheet::EnderChest) {
        item_icons.insert("baú do Ender", chest_icon(ender));
    }
    report.creative_icons = crate::hud::creative_catalog(&registry).into_iter().filter_map(|id| {
        let def = registry.get(id)?;
        let name = def.name;
        let art = if baked.placement.contains(name) {
            CreativeIconArt::LocalLegacy
        } else if inventory_models.contains_key(name)
            || id == crate::item::ITEM_COMPASS && !compass_hud.is_empty() {
            CreativeIconArt::LocalSprite
        } else if crate::icones::icone_plano_do_nome(name).is_some()
            || crate::icones::maquina_do_nome(name).is_some() {
            CreativeIconArt::TechCraft
        } else if inventory_cubes.contains_key(name) || item_icons.contains_key(name) {
            CreativeIconArt::LocalLegacy
        } else {
            CreativeIconArt::Procedural
        };
        Some(CreativeIconEntry { id, name, art })
    }).collect();
    report.items_loaded = item_icons.len();
    report.sheets_loaded = sheets.len();
    report.sheets_mapped = crate::mob_model::ENTITY_SHEET_COUNT as usize;
    // Avisos repetidos (mesmo arquivo p/ vários specs) viram um só.
    report.warnings.sort();
    report.warnings.dedup();
    report.warnings.truncate(8);

    #[cfg(feature="qa-vine-native")]
    if let Some(image)=item_icons.get("trepadeira"){drop_icons.push((crate::item::ITEM_VINE,image.clone()));}
    #[cfg(feature="qa-lily-pad")]
    if let Some(image)=item_icons.get("nenufar"){drop_icons.push((crate::item::ITEM_LILY_PAD,image.clone()));}
    #[cfg(feature="qa-recovery-compass-runtime")]
    if crate::recovery_qa::active(){
        for (id,name) in [(crate::recovery_qa::COMPASS,crate::recovery_qa::COMPASS_NAME),(crate::recovery_qa::ECHO,crate::recovery_qa::ECHO_NAME)]{
            if let Some(image)=item_icons.get(name){drop_icons.push((id,image.clone()));}
        }
    }

    #[cfg(feature="visual-approved-native-rigs")]
    let panda_art_status=panda_pack_authority(&source,&tiles);
    Ok(TexturePack { report, source_path: path.to_path_buf(), #[cfg(feature="visual-approved-native-rigs")] panda_art_status, tiles, item_icons, drop_icons, inventory_cubes, inventory_models, menu_icon_atlas, compass_hud, #[cfg(feature="qa-recovery-compass-runtime")] recovery_hud, #[cfg(feature="qa-recovery-native-items")] native_recovery_hud, #[cfg(feature="qa-recovery-native-items")] native_echo_hud, hud, sheets, paintings })
}

static GLOBAL: OnceLock<Option<TexturePack>> = OnceLock::new();

/// Explicit local environment sheet only; no network or synthesized
/// Mojang resource. The renderer will keep its previous clear color if
/// the source is absent, malformed or exceeds the bounded texture cap.
#[cfg(feature="qa-end-local-sky")]
pub(crate) fn local_end_sky(path:&Path)->Option<Image>{
    let source=Source::open(path).ok()?;
    let raw=source.read_exact_capped(&texture_rel("environment/end_sky"),2*1024*1024)?;
    let im=decode_png_capped(&raw,512,2*1024*1024).ok()?;
    (im.width==im.height&&(16..=512).contains(&im.width)&&im.rgba.len()==(im.width*im.height*4)as usize).then_some(im)
}

/// Pacote global, descoberto e carregado na primeira chamada, com resumo único.
pub fn global() -> Option<&'static TexturePack> {
    #[cfg(feature="qa-composter-runtime")]
    if let Some(pack)=crate::composter_runtime::pack(){return Some(pack);}
    #[cfg(feature="qa-recovery-compass-runtime")]
    if let Some(pack)=crate::recovery_qa::runtime_pack(){return Some(pack);}
    #[cfg(feature="qa-chiseled-bookshelf-runtime")]
    if let Some(pack)=crate::chiseled_bookshelf_runtime::pack(){return Some(pack);}
    #[cfg(feature="qa-stonecutter-runtime")]
    if let Some(data)=crate::stonecutter_station_qa::runtime_pack(){return Some(data);}
    GLOBAL
        .get_or_init(|| {
            let setting = std::env::var("TEXTURAS_MINECRAFT").ok();
            let java_ref = std::env::var_os("TECHCRAFT_JAVA_REF").map(PathBuf::from);
            match load_preferred(setting.as_deref(), &nearby_dirs(), java_ref.as_deref(), &java_roots()) {
                Ok(Some(pack)) => {
                    let report = &pack.report;
                    crate::diag::info(&format!(
                        "texturas externas: {} carregado: {} camadas (inclui animacoes), {}/{} icones de item, \
                         HUD [{}], {}/{} folhas de entidade; resto procedural",
                        report.source,
                        report.tiles_loaded,
                        report.items_loaded,
                        report.items_mapped,
                        report.hud_loaded.join(", "),
                        report.sheets_loaded,
                        report.sheets_mapped,
                    ));
                    let mut totals = [0usize; 4];
                    for entry in &report.creative_icons {
                        totals[match entry.art {
                            CreativeIconArt::LocalSprite => 0, CreativeIconArt::LocalLegacy => 1,
                            CreativeIconArt::TechCraft => 2, CreativeIconArt::Procedural => 3,
                        }] += 1;
                    }
                    crate::diag::info(&format!(
                        "Criativo: {} locais, {} aproximados, {} próprios, {} procedurais ({} IDs)",
                        totals[0], totals[1], totals[2], totals[3], report.creative_icons.len(),
                    ));
                    if std::env::var("TECHCRAFT_QA_ICONES").as_deref() == Ok("1") {
                        for entry in &report.creative_icons {
                            crate::diag::info(&format!("ICONE|{}|{:?}|{}", entry.id.0, entry.art, entry.name));
                        }
                    }
                    if !report.tiles_missing.is_empty() {
                        let shown: Vec<&str> =
                            report.tiles_missing.iter().take(12).map(|s| s.as_str()).collect();
                        crate::diag::info(&format!(
                            "texturas externas: {} tiles sem equivalente no pacote (procedural): {}{}",
                            report.tiles_missing.len(),
                            shown.join(", "),
                            if report.tiles_missing.len() > shown.len() { ", ..." } else { "" },
                        ));
                    }
                    for warning in &report.warnings {
                        crate::diag::warn(&format!("texturas externas: {warning}"));
                    }
                    Some(pack)
                }
                Ok(None) => {
                    let reason = if explicitly_off(setting.as_deref()) {
                        "desligadas pelo ambiente"
                    } else {
                        "nenhum pacote local ou cliente Java compativel"
                    };
                    crate::diag::info(&format!("texturas externas: {reason}; usando arte procedural"));
                    None
                }
                Err(error) => {
                    crate::diag::warn(&format!("texturas externas: {error}; usando arte procedural"));
                    None
                }
            }
        })
        .as_ref()
}

/// Ícone de item do pacote global, pelo nome PT (HUD).
/// Read art only during advancement QA setup. No mutation of the world
/// atlas, no ItemRegistry addition, and no lookup while drawing frames.
pub(crate) fn bake_advancement_icons(path:&Path,keys:&[String])->HashMap<String,HudSpriteMesh>{
    if keys.is_empty(){return HashMap::new();}
    Source::open(path).map(|source|inventory_models::bake_advancement_icons(&source,keys)).unwrap_or_default()
}

pub fn item_icon(name: &str) -> Option<&'static Image> {
    global()?.item_icon(name)
}

/// Sprites de HUD do pacote global, se houver pacote.
pub fn hud_sprites() -> Option<&'static HudSprites> {
    global().map(|pack| pack.hud())
}

/// Substitui no atlas procedural os tiles que o pacote tem,
/// incluindo as camadas de variante (a variante procedural perde
/// para a textura externa: mesmo desenho em toda posição, como no
/// vanilla). Devolve quantos tiles-base foram substituídos.
/// Sem pacote, não toca em nada e devolve 0.
pub fn apply_to_atlas(atlas: &mut [u8]) -> usize {
    let Some(pack) = global() else { return 0 };
    let procedural_terrain =
        std::env::var("TECHCRAFT_QA_TERRENO").as_deref() == Ok("procedural");
    apply_pack_for_terrain_ab(pack, atlas, procedural_terrain)
}

/// Versão testável de `apply_to_atlas`, com pacote explícito.
pub fn apply_pack_to_atlas(pack: &TexturePack, atlas: &mut [u8]) -> usize {
    apply_pack_for_terrain_ab(pack, atlas, false)
}

/// Para A/B: mantém desenhos procedurais apenas nos materiais da
/// cena. Itens, entidades, animações fora do terreno e HUD continuam
/// vindos do mesmo pacote nos dois modos.
pub fn apply_pack_for_terrain_ab(pack: &TexturePack, atlas: &mut [u8], procedural_terrain: bool) -> usize {
    let tile_bytes = (tex::TILE_SIZE * tex::TILE_SIZE * 4) as usize;
    let mut applied = 0;
    for (&tile, image) in &pack.tiles {
        if procedural_terrain && terrain_ab_tile(tile) { continue; }
        // O tile sempre toca a base; só os naturais enumerados
        // recebem três cópias de variante. Nada a alocar por sprite.
        let mut copy = |layer: u32| {
            let start = layer as usize * tile_bytes;
            if let Some(dst) = atlas.get_mut(start..start + tile_bytes) {
                dst.copy_from_slice(&image.rgba);
            }
        };
        copy(tile as u32);
        if let Some(index) = tex::VARIANT_TILES.iter().position(|t| *t == tile) {
            let first = tex::VARIANT_BASE + index as u32 * 3;
            for variant in 0..3 {
                copy(first + variant);
            }
        }
        applied += 1;
    }
    if !pack.tiles.contains_key(&tex::TILE_NOTE_BLOCK) {
        let from=tex::TILE_PLANKS as usize*tile_bytes;let to=tex::TILE_NOTE_BLOCK as usize*tile_bytes;
        if from+tile_bytes<=atlas.len()&&to+tile_bytes<=atlas.len(){atlas.copy_within(from..from+tile_bytes,to);}
    }
    if !pack.tiles.contains_key(&tex::TILE_BARREL_OPEN) {
        let from=tex::TILE_BARREL_TOP as usize*tile_bytes;let to=tex::TILE_BARREL_OPEN as usize*tile_bytes;
        if from+tile_bytes<=atlas.len()&&to+tile_bytes<=atlas.len(){atlas.copy_within(from..from+tile_bytes,to);}
    }
    for (&sheet, image) in &pack.sheets {
        let start = sheet.layer() as usize * tile_bytes;
        if start + tile_bytes <= atlas.len() {
            atlas[start..start + tile_bytes].copy_from_slice(&image.rgba);
        }
    }
    applied
}

fn terrain_ab_tile(tile: u16) -> bool {
    #[cfg(feature="qa-local-log-ends")]
    if matches!(tile,tex::TILE_JUNGLE_LOG_TOP|tex::TILE_ACACIA_LOG_TOP){return true;}
    matches!(tile, tex::TILE_STONE | tex::TILE_DIRT | tex::TILE_SAND
        | tex::TILE_GRASS_TOP | tex::TILE_GRASS_SIDE | tex::TILE_GRAVEL
        | tex::TILE_LOG_SIDE | tex::TILE_LOG_TOP | tex::TILE_LEAVES | tex::TILE_WATER)
        || (tex::TILE_WATER_STILL_BASE..tex::TILE_WATER_FLOW_BASE + tex::WATER_ANIM_FRAMES).contains(&tile)
}

#[cfg(test)]
mod ender_chest_art_tests {
    use super::*;
    use crate::mob_model::EntitySheet;

    #[test]
    fn folha_e_icone_do_ender_usam_recurso_local_sem_contaminar_o_bau_comum() {
        let tmp = std::env::temp_dir().join(format!("techcraft-ender-skin-{}", std::process::id()));
        let file = tmp.join(texture_rel("entity/chest/ender"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        // PNG sintético de 1 pixel, sem qualquer recurso do Minecraft.
        std::fs::write(&file, [137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 16, 141, 40, 253, 15, 0, 3, 74, 1, 226, 84, 156, 61, 133, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130]).unwrap();
        let mut atlas = tex::generate_atlas();
        let bytes = (tex::TILE_SIZE * tex::TILE_SIZE * 4) as usize;
        let prev = EntitySheet::Chest.layer() as usize * bytes;
        let ender = EntitySheet::EnderChest.layer() as usize * bytes;
        assert_eq!(atlas.len(), tex::atlas_layers() as usize * bytes);
        let following = atlas[ender+bytes..].to_vec();
        let old_chest = atlas[prev..prev+bytes].to_vec();
        assert_ne!(old_chest, atlas[ender..ender+bytes]);
        for part in crate::mob_model::ender_chest_parts() {
            assert!(crate::mob_model::part_faces(&part).into_iter()
                .all(|face| face.tile == EntitySheet::EnderChest.layer()));
        }
        let pack = load_from_path(&tmp).unwrap();
        assert!(pack.sheet(EntitySheet::Chest).is_none());
        assert_eq!(pack.sheet(EntitySheet::EnderChest).unwrap().pixel(7,7),[21,88,117,255]);
        assert_eq!(pack.item_icon("baú do Ender").unwrap().pixel(7,7),[21,88,117,255]);
        apply_pack_to_atlas(&pack,&mut atlas);
        assert_eq!(&atlas[prev..prev+bytes],old_chest);
        assert_eq!(&atlas[ender..ender+4],&[21,88,117,255]);
        assert_eq!(&atlas[ender+bytes..], following);
        std::fs::remove_dir_all(tmp).unwrap();
    }
}


#[cfg(test)]
#[test]
fn rabbit_hide_cod_rabbit_local_render_routes_distinct() {
    use crate::item::{ITEM_RABBIT_HIDE,ITEM_COOKED_COD,ITEM_COOKED_RABBIT,ItemRegistry};
    let tmp=std::env::temp_dir().join(format!("techcraft-hide-art-{}",std::process::id()));
    let cases=[
        ("item/rabbit_hide","pele de coelho",tex::TILE_RABBIT_HIDE,ITEM_RABBIT_HIDE,[30,80,110,255],[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,144,11,200,251,15,0,3,72,1,220,133,51,148,223,0,0,0,0,73,69,78,68,174,66,96,130]),
        ("item/cooked_cod","bacalhau assado",tex::TILE_COOKED_COD,ITEM_COOKED_COD,[190,70,40,255],[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,216,231,166,241,31,0,5,30,2,44,109,81,226,41,0,0,0,0,73,69,78,68,174,66,96,130]),
        ("item/cooked_rabbit","coelho assado",tex::TILE_COOKED_RABBIT,ITEM_COOKED_RABBIT,[80,190,50,255],[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,216,103,244,31,0,4,226,2,64,103,154,202,207,0,0,0,0,73,69,78,68,174,66,96,130]),
    ];
    for (path,_,_,_,_,bytes) in &cases{
        let file=tmp.join(texture_rel(path));std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file,bytes).unwrap();
    }
    let reg=ItemRegistry::new();
    let mut atlas=tex::generate_atlas();
    let bytes=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    let slice=|tile:u16|tile as usize*bytes..(tile as usize+1)*bytes;
    assert_ne!(atlas[slice(tex::TILE_COOKED_COD)],atlas[slice(tex::TILE_COOKED_RABBIT)]);
    let pack=load_from_path(&tmp).unwrap();
    apply_pack_to_atlas(&pack,&mut atlas);
    for (_,name,tile,item,rgba,_) in &cases{
        assert_eq!(reg.get(*item).unwrap().tile,*tile);
        assert_eq!(pack.item_icon(name).unwrap().pixel(0,0),*rgba);
        assert_eq!(pack.tile(*tile).unwrap().pixel(0,0),*rgba);
        assert_eq!(&atlas[slice(*tile).start..slice(*tile).start+4],rgba);
    }
    let sprites=crate::viewmodel::SpriteAtlas::com_pacote(&atlas,Some(&pack));
    for (_,_,_,item,rgba,_) in &cases[..2]{
        let hand=sprites.itens[item].camada;
        let start=(hand-sprites.primeira_camada)as usize*bytes;
        assert_eq!(&sprites.camadas[start..start+4],rgba);
        let drop=sprites.drop_layers[item]as u32;
        let start=(drop-sprites.primeira_camada)as usize*bytes;
        assert_eq!(&sprites.camadas[start..start+4],rgba);
    }
    std::fs::remove_dir_all(tmp).unwrap();
    println!("RABBIT_HIDE_COD_LOCAL_ART_OK tiles=3 icons=3 hand=2 drop=2 fallback_distinct=1");
}

#[cfg(test)]
#[test]
fn wolf_local_pale_sheets_are_distinct(){
    use crate::mob_model::EntitySheet as S;
    let tmp=std::env::temp_dir().join(format!("techcraft-wolf-art-{}",std::process::id()));
    let cases=[
        ("entity/wolf/wolf",S::WolfWild,[40,80,120,255],[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,208,8,168,248,15,0,3,132,1,240,105,106,22,91,0,0,0,0,73,69,78,68,174,66,96,130]),
        ("entity/wolf/wolf_tame",S::WolfTame,[120,40,80,255],[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,168,208,8,248,15,0,3,252,1,240,211,132,238,114,0,0,0,0,73,69,78,68,174,66,96,130]),
        ("entity/wolf/wolf_angry",S::WolfAngry,[80,120,40,255],[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130]),
    ];
    for (name,_,_,bytes) in &cases{
        let file=tmp.join(texture_rel(name));std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file,bytes).unwrap();
    }
    let mask=tmp.join(texture_rel("entity/wolf/wolf_collar"));
    std::fs::write(mask,[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,2,0,0,0,1,8,6,0,0,0,244,34,127,138,0,0,0,14,73,68,65,84,120,156,99,248,15,4,12,64,0,0,25,239,3,253,108,200,148,8,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    let pack=load_from_path(&tmp).unwrap();let mut atlas=tex::generate_atlas();let bytes=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    apply_pack_to_atlas(&pack,&mut atlas);
    for (_,sheet,rgba,_) in &cases{
        assert_eq!(pack.sheet(*sheet).unwrap().pixel(0,0),*rgba);
        let off=sheet.layer()as usize*bytes;assert_eq!(&atlas[off..off+4],rgba);
    }
    #[cfg(not(feature="qa-wolf-entity-atlas"))]
    {
    for color in crate::dye_palette::DyeColor::ALL{
        let tile=tex::wolf_collar_tile(color);
        let [r,g,b]=color.art().rgb;
        let image=pack.tile(tile).unwrap();
        assert_eq!(image.pixel(0,0),[r,g,b,255]);
        assert_eq!(image.pixel(63,0),[120,40,80,255]);
        let off=tile as usize*bytes;
        assert_eq!(&atlas[off..off+4],&[r,g,b,255]);
        assert_eq!(&atlas[off+63*4..off+64*4],&[120,40,80,255]);
    }
    println!("WOLF_COLLAR_ART_OK colors=16 base_preserved=16 startup_only=1");
    }
    std::fs::remove_dir_all(tmp).unwrap();
    println!("WOLF_LOCAL_ART_OK sheets=3");
}

#[cfg(test)]
#[test]
fn barrel_open_local_texture_and_missing_asset_falls_back_closed(){
    let root=std::env::temp_dir().join(format!("barrel-open-local-{}",std::process::id()));
    let closed=root.join(texture_rel("block/barrel_top"));
    let open=root.join(texture_rel("block/barrel_top_open"));
    std::fs::create_dir_all(closed.parent().unwrap()).unwrap();
    // PNG de um pixel criado pela fixture existente, sem arte Minecraft.
    let png=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,16,141,40,253,15,0,3,74,1,226,84,156,61,133,0,0,0,0,73,69,78,68,174,66,96,130];
    std::fs::write(&closed,png).unwrap();
    let bytes=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    let a=tex::TILE_BARREL_TOP as usize*bytes;let b=tex::TILE_BARREL_OPEN as usize*bytes;
    let mut atlas=tex::generate_atlas();
    let pack=load_from_path(&root).unwrap();
    assert!(pack.tile(tex::TILE_BARREL_TOP).is_some());assert!(pack.tile(tex::TILE_BARREL_OPEN).is_none());
    apply_pack_to_atlas(&pack,&mut atlas);
    assert_eq!(atlas[a..a+bytes],atlas[b..b+bytes]);
    std::fs::write(&open,png).unwrap();
    let pack=load_from_path(&root).unwrap();
    let image=pack.tile(tex::TILE_BARREL_OPEN).unwrap();
    let mut atlas2=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas2);
    assert_eq!(&atlas2[b..b+bytes],image.rgba.as_slice());assert_eq!(atlas[..b],atlas2[..b]);
    std::fs::remove_dir_all(root).unwrap();
    println!("BARREL_OPEN_TEXTURE_OK local=1 missing_closed_copy=1 prior_layers_exact=1");
}

#[cfg(test)]
#[test]
fn cocoa_cookie_local_art_all_paths(){
    let tmp=std::env::temp_dir().join(format!("tc-cocoa-art-{}",std::process::id()));
    let pixels=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    for asset in ["item/cookie","item/cocoa_beans","block/cocoa_stage0","block/cocoa_stage1","block/cocoa_stage2"]{
        let p=tmp.join(texture_rel(asset));std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,pixels).unwrap();
    }
    let pack=load_from_path(&tmp).unwrap();let rgba=[80,120,40,255];let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let n=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    for tile in tex::TILE_COCOA_STAGE_0..=tex::TILE_COOKIE{let i=tile as usize*n;assert_eq!(&atlas[i..i+4],&rgba);}
    for (item,name) in [(crate::item::ITEM_COOKIE,"biscoito"),(crate::dye_palette::COCOA_BEANS_ITEM,"graos de cacau")]{
        assert_eq!(pack.item_icon(name).unwrap().pixel(0,0),rgba);
        assert_eq!(pack.inventory_model_sprite(name).unwrap().rects[0].color,rgba);
        assert_eq!(pack.creative_model_sprite(name).unwrap().rects[0].color,rgba);
        assert_eq!(pack.drop_icons.iter().find(|(i,_)|*i==item).unwrap().1.pixel(0,0),rgba);
    }
    std::fs::remove_dir_all(tmp).unwrap();println!("COCOA_COOKIE_ART_OK block_stages=3 items=2 item_paths_each=5 synthetic=1");
}

#[cfg(test)]
#[test]
fn rabbit_stew_local_item_all_five_paths(){
    use crate::item::ITEM_RABBIT_STEW;
    let tmp=std::env::temp_dir().join(format!("techcraft-coelho-ensopado-art-{}",std::process::id()));
    let path=tmp.join(texture_rel("item/rabbit_stew"));std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Project-generated synthetic one-pixel PNG; no external artwork in tests.
    std::fs::write(path,[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,208,8,168,248,15,0,3,132,1,240,105,106,22,91,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    let pack=load_from_path(&tmp).unwrap();let rgba=[40,80,120,255];let n=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let off=tex::TILE_RABBIT_STEW as usize*n;
    assert_eq!(&atlas[off..off+4],&rgba);
    assert_eq!(pack.item_icon("ensopado de coelho").unwrap().pixel(0,0),rgba);
    assert_eq!(pack.inventory_model_sprite("ensopado de coelho").unwrap().rects[0].color,rgba);
    assert_eq!(pack.creative_model_sprite("ensopado de coelho").unwrap().rects[0].color,rgba);
    assert_eq!(pack.drop_icons.iter().find(|(i,_)|*i==ITEM_RABBIT_STEW).unwrap().1.pixel(0,0),rgba);
    assert_eq!(crate::vanilla_data::vanilla_keys_for("ensopado de coelho"),Some(&["item.minecraft.rabbit_stew"][..]));
    std::fs::remove_dir_all(tmp).unwrap();
    println!("RABBIT_STEW_ART_OK tile=1 hotbar=1 inventory=1 creative=1 drop=1 name=1");
}

#[cfg(test)]
#[test]
fn pumpkin_pie_local_item_all_five_paths(){
    use crate::item::ITEM_PUMPKIN_PIE;
    let tmp=std::env::temp_dir().join(format!("techcraft-torta-abobora-art-{}",std::process::id()));
    let path=tmp.join(texture_rel("item/pumpkin_pie"));std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path,[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,168,208,8,248,15,0,3,252,1,240,211,132,238,114,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    let pack=load_from_path(&tmp).unwrap();let rgba=[120,40,80,255];let n=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let off=tex::TILE_PUMPKIN_PIE as usize*n;
    assert_eq!(&atlas[off..off+4],&rgba);
    assert_eq!(pack.item_icon("torta de abobora").unwrap().pixel(0,0),rgba);
    assert_eq!(pack.inventory_model_sprite("torta de abobora").unwrap().rects[0].color,rgba);
    assert_eq!(pack.creative_model_sprite("torta de abobora").unwrap().rects[0].color,rgba);
    assert_eq!(pack.drop_icons.iter().find(|(i,_)|*i==ITEM_PUMPKIN_PIE).unwrap().1.pixel(0,0),rgba);
    assert_eq!(crate::vanilla_data::vanilla_keys_for("torta de abobora"),Some(&["item.minecraft.pumpkin_pie"][..]));
    std::fs::remove_dir_all(tmp).unwrap();
    println!("PUMPKIN_PIE_ART_OK tile=1 hotbar=1 inventory=1 creative=1 drop=1 name=1");
}

/// Independent QA loader for the eventual entity-only texture array.
/// Only called by the opt-in App QA feature. Refuses an incomplete local Java catalogue
/// rather than replacing one variant with another. No third-party art bundled.
pub fn load_wolf_variant_atlas_qa(path:&Path)->Result<Vec<Image>,String>{
    use crate::{dye_palette::DyeColor,wolf_variant::{WolfSkin,WolfVariant}};
    let source=Source::open(path)?;
    let mask=source.read_image(&texture_rel("entity/wolf/wolf_collar"))?
        .first_frame().scaled_nearest(tex::TILE_SIZE,tex::TILE_SIZE);
    let mut tiles=Vec::with_capacity(162);
    for variant in WolfVariant::ALL{
        let load=|skin|->Result<Image,String>{Ok(source.read_image(&texture_rel(&variant.texture_path(skin)))?
            .first_frame().scaled_nearest(tex::TILE_SIZE,tex::TILE_SIZE))};
        tiles.push(load(WolfSkin::Wild)?);
        tiles.push(load(WolfSkin::Angry)?);
        let tame=load(WolfSkin::Tame)?;
        for collar in DyeColor::ALL{tiles.push(tame.composite(&mask.tinted(collar.art().rgb)));}
    }
    debug_assert_eq!(tiles.len(),162);Ok(tiles)
}

#[cfg(test)]
#[test]
fn poisonous_potato_local_item_all_five_paths(){
    use crate::item::ITEM_POISONOUS_POTATO;
    let tmp=std::env::temp_dir().join(format!("techcraft-batata-venenosa-art-{}",std::process::id()));
    let path=tmp.join(texture_rel("item/poisonous_potato"));std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path,[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    let pack=load_from_path(&tmp).unwrap();let rgba=[80,120,40,255];let n=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let off=tex::TILE_POISONOUS_POTATO as usize*n;
    assert_eq!(&atlas[off..off+4],&rgba);
    assert_eq!(pack.item_icon("batata venenosa").unwrap().pixel(0,0),rgba);
    assert_eq!(pack.inventory_model_sprite("batata venenosa").unwrap().rects[0].color,rgba);
    assert_eq!(pack.creative_model_sprite("batata venenosa").unwrap().rects[0].color,rgba);
    assert_eq!(pack.drop_icons.iter().find(|(i,_)|*i==ITEM_POISONOUS_POTATO).unwrap().1.pixel(0,0),rgba);
    assert_eq!(crate::vanilla_data::vanilla_keys_for("batata venenosa"),Some(&["item.minecraft.poisonous_potato"][..]));
    std::fs::remove_dir_all(tmp).unwrap();
    println!("POISONOUS_POTATO_ART_OK tile=1 hotbar=1 inventory=1 creative=1 drop=1 name=1");

}

#[cfg(test)]
#[test]
fn witch_sheet_64x128_retains_each_texel_in_two_local_atlas_layers(){
    let mut rgba=Vec::with_capacity(64*128*4);
    for y in 0..128u8{for x in 0..64u8{rgba.extend_from_slice(&[x,y,x^y,255]);}}
    let img=Image{width:64,height:128,rgba};
    let (body,hat)=split_witch_sheet(&img).unwrap();
    assert_eq!((body.width,body.height),(64,64));
    assert_eq!((hat.width,hat.height),(64,64));
    for y in 0..64{for x in 0..64{
        assert_eq!(body.pixel(x,y),img.pixel(x,y));
        assert_eq!(hat.pixel(x,y),img.pixel(x,y+64));
    }}
    assert!(split_witch_sheet(&img.first_frame()).is_none());
    let mut pack=TexturePack{report:PackReport::default(),source_path:PathBuf::new(),#[cfg(feature="visual-approved-native-rigs")] panda_art_status:[None;2],
        tiles:HashMap::new(),item_icons:HashMap::new(),drop_icons:Vec::new(),
        inventory_cubes:HashMap::new(),inventory_models:HashMap::new(),
        menu_icon_atlas:None,compass_hud:Vec::new(),#[cfg(feature="qa-recovery-compass-runtime")] recovery_hud:Vec::new(),#[cfg(feature="qa-recovery-native-items")] native_recovery_hud:Vec::new(),#[cfg(feature="qa-recovery-native-items")] native_echo_hud:None,hud:HudSprites::default(),
        sheets:HashMap::new(),paintings:crate::painting::Catalog::default()};
    let mut before=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut before);
    let mut after=before.clone();
    pack.sheets.insert(crate::mob_model::EntitySheet::WitchBody,body.clone());
    pack.sheets.insert(crate::mob_model::EntitySheet::WitchHat,hat.clone());
    apply_pack_to_atlas(&pack,&mut after);
    let bytes=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    let prefix=tex::TILE_WITCH_BODY as usize*bytes;
    assert_eq!(tex::TILE_SWEET_BERRIES+1,tex::TILE_WITCH_BODY);
    assert_eq!(before[..prefix],after[..prefix]);
    assert_eq!(&after[prefix..prefix+bytes],&body.rgba);
    assert_eq!(&after[prefix+bytes..prefix+2*bytes],&hat.rgba);
    println!("WITCH_ATLAS_PREFIX_OK old_layers={} new_layers=2 prior_bytes={prefix} changed=0",tex::TILE_WITCH_BODY);
    println!("WITCH_TEXTURE_OK source=64x128 texels=8192 halves=2 loss=0");
}

#[cfg(test)]
#[test]
fn wolf_variant_local_27_skins_and_162_layers(){
    use crate::{wolf_variant::{WolfVariant as V,WolfSkin as S},dye_palette::DyeColor as C};
    let tmp=std::env::temp_dir().join(format!("techcraft-lobo-variantes-{}",std::process::id()));
    let fixture:[&[u8];27]=[
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,144,115,219,242,31,0,3,182,2,24,162,76,143,34,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,80,246,220,248,31,0,3,205,2,29,112,74,225,234,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,208,240,89,247,31,0,3,228,2,34,137,60,58,100,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,208,245,95,253,31,0,3,251,2,39,198,164,57,32,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,48,10,90,241,31,0,4,18,2,44,155,127,86,20,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,48,15,93,250,31,0,4,41,2,49,146,18,40,16,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,176,137,88,244,31,0,4,64,2,54,160,229,72,225,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,112,140,158,255,31,0,4,87,2,59,75,219,208,13,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,112,139,155,243,31,0,4,110,2,64,76,151,175,127,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,240,78,156,249,31,0,4,133,2,69,35,170,125,224,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,72,153,246,31,0,4,156,2,74,110,203,51,228,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,77,159,252,31,0,4,179,2,79,5,56,213,48,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,136,202,154,240,31,0,4,202,2,84,191,12,79,148,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,136,207,237,253,15,0,4,225,2,89,123,166,36,181,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,72,41,232,250,15,0,4,248,2,94,74,225,239,195,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,200,44,110,255,15,0,5,15,2,99,113,64,78,86,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,200,43,107,249,15,0,5,38,2,104,158,95,188,38,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,40,174,108,252,15,0,5,61,2,109,189,155,106,247,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,168,168,169,251,15,0,5,84,2,114,21,107,144,251,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,168,173,175,254,15,0,5,107,2,119,148,246,165,182,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,104,106,170,248,15,0,5,130,2,124,42,62,204,111,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,104,111,45,253,15,0,5,153,2,129,184,16,232,116,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,232,233,40,250,15,0,5,176,2,134,111,229,64,150,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,152,216,157,255,31,0,5,199,2,139,64,17,230,8,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,152,214,151,243,31,0,5,222,2,144,71,33,26,53,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,152,61,49,243,63,0,5,245,2,149,208,190,179,176,0,0,0,0,73,69,78,68,174,66,96,130],
        &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,88,48,37,237,63,0,6,12,2,154,174,65,120,36,0,0,0,0,73,69,78,68,174,66,96,130],
    ];
    let colors:[[u8;4];27]=[[30,70,180,255],[35,73,177,255],[40,76,174,255],[45,79,171,255],[50,82,168,255],[55,85,165,255],[60,88,162,255],[65,91,159,255],[70,94,156,255],[75,97,153,255],[80,100,150,255],[85,103,147,255],[90,106,144,255],[95,109,141,255],[100,112,138,255],[105,115,135,255],[110,118,132,255],[115,121,129,255],[120,124,126,255],[125,127,123,255],[130,130,120,255],[135,133,117,255],[140,136,114,255],[145,139,111,255],[150,142,108,255],[155,145,105,255],[160,148,102,255]];
    for v in V::ALL{for skin in S::ALL{
        let path=tmp.join(texture_rel(&v.texture_path(skin)));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path,fixture[v as usize*3+skin as usize]).unwrap();
    }}
    let mask=tmp.join(texture_rel("entity/wolf/wolf_collar"));
    std::fs::write(&mask,[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,2,0,0,0,1,8,6,0,0,0,244,34,127,138,0,0,0,14,73,68,65,84,120,156,99,248,15,4,12,64,0,0,25,239,3,253,108,200,148,8,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    let atlas=load_wolf_variant_atlas_qa(&tmp).unwrap();assert_eq!(atlas.len(),162);
    for v in V::ALL{for skin in S::ALL{for collar in C::ALL{
        let image=&atlas[v.entity_layer(skin,collar)as usize];
        let base=colors[v as usize*3+skin as usize];
        assert_eq!(image.pixel(63,0),base);
        if skin==S::Tame{
            let [r,g,b]=collar.art().rgb;assert_eq!(image.pixel(0,0),[r,g,b,255]);
        }else{assert_eq!(image.pixel(0,0),base);}
    }}}
    std::fs::remove_file(tmp.join(texture_rel(&V::Snowy.texture_path(S::Angry)))).unwrap();
    assert!(load_wolf_variant_atlas_qa(&tmp).is_err(),"missing variant must not use pale fallback");
    std::fs::remove_dir_all(tmp).unwrap();
    println!("WOLF_VARIANTS_LOCAL_ART_OK skins=27 layers=162 colors=16 missing_rejected=1");
}

#[cfg(test)]
#[test]
fn armadillo_local_sheet_and_item_sprites(){
    let tmp=std::env::temp_dir().join(format!("techcraft-tatu-art-{}",std::process::id()));
    let path=tmp.join(texture_rel("entity/armadillo"));std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(path,[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,208,8,168,248,15,0,3,132,1,240,105,106,22,91,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    let path=tmp.join(texture_rel("item/brush"));std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(path,[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,112,75,105,250,15,0,4,76,2,44,160,157,71,181,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    let path=tmp.join(texture_rel("item/armadillo_scute"));std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(path,[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,168,8,208,248,15,0,4,36,1,240,183,238,60,203,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    let path=tmp.join(texture_rel("item/wolf_armor"));std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(path,[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,208,8,168,248,15,0,3,132,1,240,105,106,22,91,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    let pack=load_from_path(&tmp).unwrap();
    for (id,name,tile,rgba) in [
        (crate::item::ITEM_ARMADILLO_SCUTE,"escama de tatu",tex::TILE_ARMADILLO_SCUTE,[120,80,40,255]),
        (crate::item::ITEM_BRUSH,"pincel",tex::TILE_BRUSH,[70,100,130,255]),
        (crate::item::ITEM_WOLF_ARMOR,"armadura de lobo",tex::TILE_WOLF_ARMOR_ITEM,[40,80,120,255]) ]{
        assert_eq!(pack.tile(tile).unwrap().pixel(0,0),rgba);
        assert_eq!(pack.item_icon(name).unwrap().pixel(0,0),rgba);
        assert_eq!(pack.inventory_model_sprite(name).unwrap().rects[0].color,rgba);
        assert_eq!(pack.creative_model_sprite(name).unwrap().rects[0].color,rgba);
        assert_eq!(pack.drop_icons.iter().find(|(i,_)|*i==id).unwrap().1.pixel(0,0),rgba);
    }
    assert_eq!(crate::vanilla_data::vanilla_keys_for("armadura de lobo"),Some(&["item.minecraft.wolf_armor"][..]));
    println!("WOLF_ARMOR_ITEM_ART_OK items=3 tile=3 hotbar=3 inventory=3 creative=3 drop=3 name=1");
    assert_eq!(pack.sheet(crate::mob_model::EntitySheet::Armadillo).unwrap().pixel(0,0),[40,80,120,255]);
    assert_eq!(pack.tile(tex::TILE_BRUSH).unwrap().pixel(0,0),[70,100,130,255]);
    assert_eq!(pack.tile(tex::TILE_ARMADILLO_SCUTE).unwrap().pixel(0,0),[120,80,40,255]);
    let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let n=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    for (tile,rgba) in [(tex::TILE_ARMADILLO_SHEET,[40,80,120,255]),(tex::TILE_BRUSH,[70,100,130,255]),(tex::TILE_ARMADILLO_SCUTE,[120,80,40,255])]{
        let off=tile as usize*n;assert_eq!(&atlas[off..off+4],&rgba);
    }
    std::fs::remove_dir_all(tmp).unwrap();println!("ARMADILLO_LOCAL_ART_OK sheet=1 sprites=2");
}

#[cfg(test)]
#[test]
fn salmon_local_sheet_bucket_and_routes_without_assets(){
    use crate::{mob_model::{EntitySheet,salmon_parts,part_faces},item::{ITEM_SALMON_BUCKET,ItemRegistry}};
    let root=std::env::temp_dir().join(format!("techcraft-salmon-art-{}",std::process::id()));
    let pix_a=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,216,231,166,241,31,0,5,30,2,44,109,81,226,41,0,0,0,0,73,69,78,68,174,66,96,130];
    let pix_b=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,144,11,200,251,15,0,3,72,1,220,133,51,148,223,0,0,0,0,73,69,78,68,174,66,96,130];
    for (path,png) in [("item/salmon_bucket",pix_a),("entity/fish/salmon",pix_b)]{
        let p=root.join(texture_rel(path));std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,png).unwrap();
    }
    let pack=load_from_path(&root).unwrap();let mut atlas=tex::generate_atlas();
    let bytes=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    let slice=|tile:u16|tile as usize*bytes..(tile as usize+1)*bytes;
    let previous=atlas[..slice(tex::TILE_SALMON_BUCKET).start].to_vec();
    assert_eq!(tex::TILE_SALMON_BUCKET,tex::TILE_WOLF_ARMOR_ITEM+1);
    assert_eq!(tex::TILE_SALMON_SHEET,tex::TILE_SALMON_BUCKET+1);
    assert_ne!(atlas[slice(tex::TILE_COD_BUCKET)],atlas[slice(tex::TILE_SALMON_BUCKET)]);
    assert_eq!(ItemRegistry::new().get(ITEM_SALMON_BUCKET).unwrap().tile,tex::TILE_SALMON_BUCKET);
    assert_eq!(pack.item_icon("balde de salmão").unwrap().pixel(0,0),[190,70,40,255]);
    assert_eq!(pack.sheet(EntitySheet::Salmon).unwrap().pixel(0,0),[30,80,110,255]);
    apply_pack_to_atlas(&pack,&mut atlas);assert_eq!(&atlas[..slice(tex::TILE_SALMON_BUCKET).start],&previous);
    assert_eq!(&atlas[slice(tex::TILE_SALMON_BUCKET).start..slice(tex::TILE_SALMON_BUCKET).start+4],&[190,70,40,255]);
    assert_eq!(&atlas[slice(tex::TILE_SALMON_SHEET).start..slice(tex::TILE_SALMON_SHEET).start+4],&[30,80,110,255]);
    let sprites=crate::viewmodel::SpriteAtlas::com_pacote(&atlas,Some(&pack));
    let hand=sprites.itens[&ITEM_SALMON_BUCKET].camada;let drop=sprites.drop_layers[&ITEM_SALMON_BUCKET]as u32;
    for layer in [hand,drop]{let start=(layer-sprites.primeira_camada)as usize*bytes;assert_eq!(&sprites.camadas[start..start+4],&[190,70,40,255]);}
    let still=salmon_parts(0.,true);let swim=salmon_parts(3.,true);assert_ne!(still[1],swim[1]);assert_eq!(still[0],swim[0]);
    for p in swim{
        for face in part_faces(&p){assert_eq!(face.tile,tex::TILE_SALMON_SHEET);
            assert!(face.uvs.iter().flatten().all(|v|v.is_finite()&&(0.0..=1.0).contains(v)));
        }
    }
    std::fs::remove_dir_all(root).unwrap();
    println!("FISH_SALMON_ART_OK appended=2 old_layers=exact sheet=1 icon=1 hand=1 drop=1 parts=8");
}

#[cfg(test)]
#[test]
fn sweet_berry_local_art_all_paths(){
    let root=std::env::temp_dir().join(format!("tc-berry-art-{}",std::process::id()));
    let png=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    for path in ["item/sweet_berries","block/sweet_berry_bush_stage0","block/sweet_berry_bush_stage1","block/sweet_berry_bush_stage2","block/sweet_berry_bush_stage3"]{
        let p=root.join(texture_rel(path));std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,png).unwrap();
    }
    let pack=load_from_path(&root).unwrap();let rgba=[80,120,40,255];let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let n=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    for tile in tex::TILE_SWEET_BERRY_FIRST..=tex::TILE_SWEET_BERRIES{let i=tile as usize*n;assert_eq!(&atlas[i..i+4],&rgba);}
    assert_eq!(pack.item_icon("bagas doces").unwrap().pixel(0,0),rgba);
    assert_eq!(pack.inventory_model_sprite("bagas doces").unwrap().rects[0].color,rgba);
    assert_eq!(pack.creative_model_sprite("bagas doces").unwrap().rects[0].color,rgba);
    assert_eq!(pack.drop_icons.iter().find(|(id,_)|*id==crate::item::ITEM_SWEET_BERRIES).unwrap().1.pixel(0,0),rgba);
    std::fs::remove_dir_all(root).unwrap();println!("SWEET_BERRY_ART_OK stages=4 item_paths=5 synthetic=1");
}

#[cfg(test)]
#[test]
fn note_block_local_texture_and_prior_atlas_exact(){
    let root=std::env::temp_dir().join(format!("note-local-{}",std::process::id()));
    let local=root.join(texture_rel("block/note_block"));let plank=root.join(texture_rel("block/oak_planks"));
    std::fs::create_dir_all(local.parent().unwrap()).unwrap();
    let png=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,16,141,40,253,15,0,3,74,1,226,84,156,61,133,0,0,0,0,73,69,78,68,174,66,96,130];
    std::fs::write(&plank,png).unwrap();
    let bytes=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;let a=tex::TILE_PLANKS as usize*bytes;let b=tex::TILE_NOTE_BLOCK as usize*bytes;
    let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&load_from_path(&root).unwrap(),&mut atlas);
    assert_eq!(atlas[a..a+bytes],atlas[b..b+bytes]);
    let note_layer=tex::TILE_NOTE_PARTICLE as usize*bytes;
    assert!(atlas[note_layer..note_layer+bytes].iter().all(|&v|v==0));
    std::fs::write(&local,png).unwrap();
    let note=root.join(texture_rel("particle/note"));std::fs::create_dir_all(note.parent().unwrap()).unwrap();std::fs::write(note,png).unwrap();
    let pack=load_from_path(&root).unwrap();let mut atlas2=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas2);
    assert_eq!(&atlas2[b..b+bytes],pack.tile(tex::TILE_NOTE_BLOCK).unwrap().rgba.as_slice());assert_eq!(atlas[..b],atlas2[..b]);
    assert_eq!(&atlas2[note_layer..note_layer+bytes],pack.tile(tex::TILE_NOTE_PARTICLE).unwrap().rgba.as_slice());
    assert!(pack.item_icon("bloco musical").is_some());
    assert!(pack.inventory_icon("bloco musical").is_some());
    assert!(pack.inventory_model_sprite("bloco musical").is_some());
    assert!(pack.creative_model_sprite("bloco musical").is_some());
    std::fs::remove_dir_all(root).unwrap();
    println!("NOTE_LOCAL_TEXTURE_OK local=1 missing_planks=1 prior_layers_exact=1 hotbar=1 inventory=1 creative=1");
}

#[cfg(test)]
#[test]
fn glow_vine_local_art_all_paths(){
    let root=std::env::temp_dir().join(format!("tc-vine-art-{}",std::process::id()));
    let png=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    for name in ["item/glow_berries","block/cave_vines","block/cave_vines_lit","block/cave_vines_plant","block/cave_vines_plant_lit"]{
        let p=root.join(texture_rel(name));std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,png).unwrap();
    }
    let pack=load_from_path(&root).unwrap();let rgba=[80,120,40,255];let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let n=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    for tile in tex::TILE_CAVE_VINE_FIRST..=tex::TILE_GLOW_BERRIES{let i=tile as usize*n;assert_eq!(&atlas[i..i+4],&rgba);}
    assert_eq!(pack.item_icon("bagas luminosas").unwrap().pixel(0,0),rgba);
    assert_eq!(pack.inventory_model_sprite("bagas luminosas").unwrap().rects[0].color,rgba);
    assert_eq!(pack.creative_model_sprite("bagas luminosas").unwrap().rects[0].color,rgba);
    assert_eq!(pack.drop_icons.iter().find(|(id,_)|*id==crate::item::ITEM_GLOW_BERRIES).unwrap().1.pixel(0,0),rgba);
    std::fs::remove_dir_all(root).unwrap();println!("GLOW_VINE_ART_OK models=4 item_paths=5 synthetic=1");
}

#[cfg(test)]
#[test]
fn mushroom_stew_bowl_art_five_paths(){
    let root=std::env::temp_dir().join(format!("tc-mushroom-stew-art-{}",std::process::id()));
    let png=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    for name in ["item/mushroom_stew","item/bowl"]{
        let p=root.join(texture_rel(name));std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,png).unwrap();
    }
    let pack=load_from_path(&root).unwrap();let rgba=[80,120,40,255];let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let n=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    for (id,name,tile) in [(crate::item::ITEM_MUSHROOM_STEW,"ensopado de cogumelos",tex::TILE_MUSHROOM_STEW),(crate::item::ITEM_BOWL,"tigela",tex::TILE_BOWL)]{
        let i=tile as usize*n;assert_eq!(&atlas[i..i+4],&rgba);
        assert_eq!(pack.item_icon(name).unwrap().pixel(0,0),rgba);
        assert_eq!(pack.inventory_model_sprite(name).unwrap().rects[0].color,rgba);
        assert_eq!(pack.creative_model_sprite(name).unwrap().rects[0].color,rgba);
        assert_eq!(pack.drop_icons.iter().find(|(i,_)|*i==id).unwrap().1.pixel(0,0),rgba);
    }
    std::fs::remove_dir_all(root).unwrap();println!("MUSHROOM_STEW_ART_OK items=2 paths_each=5 synthetic=1 atlas_unchanged=1");
}

#[cfg(test)]
#[test]
fn beetroot_soup_art_five_paths(){
    let root=std::env::temp_dir().join(format!("tc-beetroot-soup-art-{}",std::process::id()));
    let png=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    for name in ["item/beetroot_soup","item/beetroot","item/beetroot_seeds"]{
        let p=root.join(texture_rel(name));std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,png).unwrap();
    }
    let pack=load_from_path(&root).unwrap();let rgba=[80,120,40,255];let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let n=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    for (id,name,tile) in [(crate::item::ITEM_BEETROOT_SOUP,"sopa de beterraba",tex::TILE_BEETROOT_SOUP),(crate::item::ITEM_BEETROOT,"beterraba",tex::TILE_BEETROOT_ITEM)]{
        let i=tile as usize*n;assert_eq!(&atlas[i..i+4],&rgba);
        assert_eq!(pack.item_icon(name).unwrap().pixel(0,0),rgba);
        assert_eq!(pack.inventory_model_sprite(name).unwrap().rects[0].color,rgba);
        assert_eq!(pack.creative_model_sprite(name).unwrap().rects[0].color,rgba);
        assert_eq!(pack.drop_icons.iter().find(|(i,_)|*i==id).unwrap().1.pixel(0,0),rgba);
    }
    std::fs::remove_dir_all(root).unwrap();println!("BEETROOT_SOUP_ART_OK items=2 paths_each=5 synthetic=1 atlas_unchanged=1");
}

#[cfg(test)]
#[test]
fn enchanted_golden_apple_art_uses_local_sprite(){
    let root=std::env::temp_dir().join(format!("tc-enchanted-golden-art-{}",std::process::id()));
    let png=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    for asset in ["item/enchanted_golden_apple","item/golden_apple"]{
        let p=root.join(texture_rel(asset));std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,png).unwrap();
    }
    let pack=load_from_path(&root).unwrap();let name="maca dourada encantada";let rgba=[80,120,40,255];
    assert_eq!(pack.item_icon(name).unwrap().pixel(0,0),rgba);
    assert_eq!(pack.inventory_model_sprite(name).unwrap().rects[0].color,rgba);
    assert_eq!(pack.creative_model_sprite(name).unwrap().rects[0].color,rgba);
    let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let baked=crate::viewmodel::SpriteAtlas::com_pacote(&atlas,Some(&pack));
    let sprite=baked.itens.get(&crate::item::ITEM_ENCHANTED_GOLDEN_APPLE).unwrap();
    let i=(sprite.camada-baked.primeira_camada) as usize*64*64*4;
    assert_eq!(&baked.camadas[i..i+4],&rgba);
    std::fs::remove_dir_all(root).unwrap();
    println!("ENCHANTED_GOLDEN_APPLE_ART_OK paths=5 source=local_fixture world_atlas_unchanged=1 glint_not_claimed=1");
}

#[cfg(test)]
#[test]
fn puffer_local_sheet_bucket_and_routes_without_assets(){
    use crate::{mob_model::{EntitySheet,puffer_parts,part_faces},item::{ITEM_PUFFERFISH_BUCKET,ItemRegistry}};
    let root=std::env::temp_dir().join(format!("techcraft-puffer-art-{}",std::process::id()));
    let pix_a=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,216,231,166,241,31,0,5,30,2,44,109,81,226,41,0,0,0,0,73,69,78,68,174,66,96,130];
    let pix_b=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,144,11,200,251,15,0,3,72,1,220,133,51,148,223,0,0,0,0,73,69,78,68,174,66,96,130];
    for (path,png) in [("item/pufferfish_bucket",pix_a),("entity/fish/pufferfish",pix_b)]{
        let p=root.join(texture_rel(path));std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,png).unwrap();
    }
    let pack=load_from_path(&root).unwrap();let mut atlas=tex::generate_atlas();
    let bytes=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    let slice=|tile:u16|tile as usize*bytes..(tile as usize+1)*bytes;
    let previous=atlas[..slice(tex::TILE_PUFFERFISH_BUCKET).start].to_vec();
    assert_eq!(tex::TILE_PUFFERFISH_BUCKET,tex::TILE_GLOW_BERRIES+1);
    assert_eq!(tex::TILE_PUFFERFISH_SHEET,tex::TILE_PUFFERFISH_BUCKET+1);
    assert_ne!(atlas[slice(tex::TILE_COD_BUCKET)],atlas[slice(tex::TILE_PUFFERFISH_BUCKET)]);
    assert_eq!(ItemRegistry::new().get(ITEM_PUFFERFISH_BUCKET).unwrap().tile,tex::TILE_PUFFERFISH_BUCKET);
    assert_eq!(pack.item_icon("balde de baiacu").unwrap().pixel(0,0),[190,70,40,255]);
    assert_eq!(pack.sheet(EntitySheet::Pufferfish).unwrap().pixel(0,0),[30,80,110,255]);
    apply_pack_to_atlas(&pack,&mut atlas);assert_eq!(&atlas[..slice(tex::TILE_PUFFERFISH_BUCKET).start],&previous);
    assert_eq!(&atlas[slice(tex::TILE_PUFFERFISH_BUCKET).start..slice(tex::TILE_PUFFERFISH_BUCKET).start+4],&[190,70,40,255]);
    assert_eq!(&atlas[slice(tex::TILE_PUFFERFISH_SHEET).start..slice(tex::TILE_PUFFERFISH_SHEET).start+4],&[30,80,110,255]);
    let sprites=crate::viewmodel::SpriteAtlas::com_pacote(&atlas,Some(&pack));
    let hand=sprites.itens[&ITEM_PUFFERFISH_BUCKET].camada;let drop=sprites.drop_layers[&ITEM_PUFFERFISH_BUCKET]as u32;
    for layer in [hand,drop]{let start=(layer-sprites.primeira_camada)as usize*bytes;assert_eq!(&sprites.camadas[start..start+4],&[190,70,40,255]);}
    use crate::pufferfish::PuffState;
    for (state,count) in [(PuffState::Small,6),(PuffState::Medium,11),(PuffState::Full,13)]{
        let (parts,n)=puffer_parts(state,3.);assert_eq!(n,count);
        for p in parts.into_iter().take(n){
            for face in part_faces(&p){assert_eq!(face.tile,tex::TILE_PUFFERFISH_SHEET);
                assert!(face.uvs.iter().flatten().all(|v|v.is_finite()&&(0.0..=1.0).contains(v)),"{state:?} {:?}",face.uvs);
            }
        }
    }
    std::fs::remove_dir_all(root).unwrap();
    println!("PUFFER_ART_OK appended=2 old_layers=exact sheet=1 icon=1 hand=1 drop=1 states=6_11_13");
}

#[cfg(test)]
#[test]
fn tropical_local_art_all_masks_and_models(){
    use crate::{mob_model::{EntitySheet,tropical_parts,part_faces},item::{ITEM_TROPICAL_FISH_BUCKET,ItemRegistry}};
    let root=std::env::temp_dir().join(format!("techcraft-tropical-art-{}",std::process::id()));
    let pix_a=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,216,231,166,241,31,0,5,30,2,44,109,81,226,41,0,0,0,0,73,69,78,68,174,66,96,130];
    let pix_b=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,144,11,200,251,15,0,3,72,1,220,133,51,148,223,0,0,0,0,73,69,78,68,174,66,96,130];
    let write=|name:&str,png:&[u8]|{let p=root.join(texture_rel(name));std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,png).unwrap();};
    write("item/tropical_fish_bucket",&pix_a);write("entity/fish/tropical_a",&pix_a);write("entity/fish/tropical_b",&pix_b);
    for b in ["a","b"]{for i in 1..=6{write(&format!("entity/fish/tropical_{b}_pattern_{i}"),if i%2==1{&pix_a}else{&pix_b});}}
    let pack=load_from_path(&root).unwrap();let mut atlas=tex::generate_atlas();let bytes=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    let old=atlas[..tex::TILE_TROPICAL_FISH_BUCKET as usize*bytes].to_vec();
    assert_eq!(tex::TILE_TROPICAL_FISH_BUCKET,tex::TILE_PUFFERFISH_SHEET+1);
    assert_eq!(ItemRegistry::new().get(ITEM_TROPICAL_FISH_BUCKET).unwrap().tile,tex::TILE_TROPICAL_FISH_BUCKET);
    assert_eq!(pack.item_icon("balde de peixe tropical").unwrap().pixel(0,0),[190,70,40,255]);
    assert_eq!(pack.sheet(EntitySheet::TropicalA).unwrap().pixel(0,0),[190,70,40,255]);assert_eq!(pack.sheet(EntitySheet::TropicalB).unwrap().pixel(0,0),[30,80,110,255]);
    apply_pack_to_atlas(&pack,&mut atlas);assert_eq!(&atlas[..old.len()],&old);
    for i in 0..12{let tile=tex::TILE_TROPICAL_PATTERN_FIRST+i;let rgba=if i%2==0{[190,70,40,255]}else{[30,80,110,255]};
        assert_eq!(pack.tile(tile).unwrap().pixel(0,0),rgba);let o=tile as usize*bytes;assert_eq!(&atlas[o..o+4],&rgba);}
    let sprites=crate::viewmodel::SpriteAtlas::com_pacote(&atlas,Some(&pack));let hand=sprites.itens[&ITEM_TROPICAL_FISH_BUCKET].camada;let drop=sprites.drop_layers[&ITEM_TROPICAL_FISH_BUCKET]as u32;
    for layer in [hand,drop]{let start=(layer-sprites.primeira_camada)as usize*bytes;assert_eq!(&sprites.camadas[start..start+4],&[190,70,40,255]);}
    for (large,n) in [(false,5),(true,6)]{let (parts,count)=tropical_parts(large,3.,true);assert_eq!(count,n);
        let (still,_)=tropical_parts(large,0.,true);assert_ne!(parts[1],still[1]);
        for p in parts.into_iter().take(n){for face in part_faces(&p){assert_eq!(face.tile,if large{tex::TILE_TROPICAL_B}else{tex::TILE_TROPICAL_A});
            assert!(face.uvs.iter().flatten().all(|v|v.is_finite()&&(0.0..=1.0).contains(v)),"{large} {:?}",face.uvs);}}
    }
    std::fs::remove_dir_all(root).unwrap();
    println!("TROPICAL_ART_OK appended=15 old_layers=exact masks=12 sheets=2 icon=1 hand=1 drop=1 parts=5_6");
}

#[cfg(test)]
#[test]
fn slime_local_ball_and_sheets_preserve_prior_atlas(){
    let root=std::env::temp_dir().join(format!("tc-slime-art-{}",std::process::id()));
    struct Remove(std::path::PathBuf);impl Drop for Remove{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Remove(root.clone());
    let pixel=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    for rel in ["item/slime_ball","entity/slime/slime","entity/slime/magmacube"]{
        let path=root.join(format!("assets/minecraft/textures/{rel}.png"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(path,pixel).unwrap();
    }
    let pack=load_from_path(&root).unwrap();let rgba=[80,120,40,255];let before=tex::generate_atlas();let mut after=before.clone();
    apply_pack_to_atlas(&pack,&mut after);
    let bytes=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    assert_eq!(before[..tex::TILE_SLIME_BALL as usize*bytes],after[..tex::TILE_SLIME_BALL as usize*bytes]);
    for tile in [tex::TILE_SLIME_BALL,tex::TILE_SLIME_SHEET,tex::TILE_MAGMA_CUBE_SHEET]{
        let at=tile as usize*bytes;assert_eq!(&after[at..at+4],&rgba);
    }
    assert_eq!(pack.item_icon("bola de slime").unwrap().pixel(0,0),rgba);
    assert_eq!(pack.inventory_model_sprite("bola de slime").unwrap().rects[0].color,rgba);
    assert_eq!(pack.creative_model_sprite("bola de slime").unwrap().rects[0].color,rgba);
    assert_eq!(pack.drop_icons.iter().find(|(id,_)|*id==crate::item::ITEM_SLIME_BALL).unwrap().1.pixel(0,0),rgba);
    assert_eq!(crate::vanilla_data::vanilla_keys_for("bola de slime"),Some(&["item.minecraft.slime_ball"][..]));
    println!("SLIME_ATLAS_PREFIX_OK old_layers={} new_layers=3 prior_bytes={} changed=0",tex::TILE_SLIME_BALL,tex::TILE_SLIME_BALL as usize*bytes);
    let hand=crate::viewmodel::SpriteAtlas::com_pacote(&after,Some(&pack));
    assert!(!hand.itens[&crate::item::ITEM_SLIME_BALL].malha.is_empty());
    println!("SLIME_ART_OK layers=3 prefix_exact=1 hotbar=1 inventory=1 creative=1 drop=1 local_sheets=2");
}

#[cfg(test)]
#[test]
fn husk_local_sheet_preserves_prior_atlas(){
    let root=std::env::temp_dir().join(format!("tc-husk-art-{}",std::process::id()));
    struct Remove(std::path::PathBuf);impl Drop for Remove{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Remove(root.clone());
    let pixel=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    let path=root.join("assets/minecraft/textures/entity/zombie/husk.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(path,pixel).unwrap();
    let pack=load_from_path(&root).unwrap();let before=tex::generate_atlas();let mut after=before.clone();apply_pack_to_atlas(&pack,&mut after);
    let at=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize*tex::TILE_HUSK_SHEET as usize;
    assert_eq!(before[..at],after[..at]);assert_eq!(&after[at..at+4],&[80,120,40,255]);
    assert_eq!(crate::mob_model::EntitySheet::Husk.layer(),tex::TILE_HUSK_SHEET);
    println!("HUSK_ART_OK local_sheet=1 prefix_exact=1");
}

#[cfg(test)]
#[test]
fn cave_spider_local_sheet_preserves_prior_atlas(){
    let root=std::env::temp_dir().join(format!("tc-cave-art-{}",std::process::id()));
    struct Remove(std::path::PathBuf);impl Drop for Remove{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Remove(root.clone());
    let pixel=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    let path=root.join("assets/minecraft/textures/entity/spider/cave_spider.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(path,pixel).unwrap();
    let pack=load_from_path(&root).unwrap();let before=tex::generate_atlas();let mut after=before.clone();apply_pack_to_atlas(&pack,&mut after);
    let at=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize*tex::TILE_CAVE_SPIDER_SHEET as usize;
    assert_eq!(before[..at],after[..at]);assert_eq!(&after[at..at+4],&[80,120,40,255]);
    assert_eq!(crate::mob_model::EntitySheet::CaveSpider.layer(),tex::TILE_CAVE_SPIDER_SHEET);
    println!("CAVE_SPIDER_ART_OK local_sheet=1 prefix_exact=1");
}


#[cfg(test)]
#[test]
fn tipped_arrow_local_head_tint_and_base_preserve_prior(){
    let root=std::env::temp_dir().join(format!("tc-tipped-art-{}",std::process::id()));
    struct Remove(std::path::PathBuf);impl Drop for Remove{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Remove(root.clone());
    let folder=root.join("assets/minecraft/textures/item");std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("tipped_arrow_head.png"),[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,2,0,0,0,2,8,6,0,0,0,114,182,13,36,0,0,0,16,73,68,65,84,120,156,99,248,15,4,12,32,0,99,0,0,87,186,7,249,172,152,168,44,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    std::fs::write(folder.join("tipped_arrow_base.png"),[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,2,0,0,0,2,8,6,0,0,0,114,182,13,36,0,0,0,18,73,68,65,84,120,156,99,96,0,130,128,10,141,255,12,48,6,0,25,103,3,223,21,85,135,223,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    let pack=load_from_path(&root).unwrap();
    let id=crate::tipped_arrow::item_for_key("slowness").unwrap();let d=crate::tipped_arrow::definition(id).unwrap();
    let color=crate::tipped_arrow::color(d.kind).unwrap();assert_eq!(color,[139,175,224]);
    let expected=[139,175,224,255];let base=[80,120,40,255];
    let icon=pack.item_icon(d.name).unwrap();assert_eq!(icon.pixel(0,0),expected);assert_eq!(icon.pixel(15,0),base);
    assert!(pack.inventory_model_sprite(d.name).is_some());assert!(pack.creative_model_sprite(d.name).is_some());
    let drop=&pack.drop_icons.iter().find(|(i,_)|*i==id).unwrap().1;assert_eq!(drop.pixel(0,0),expected);assert_eq!(drop.pixel(1,0),base);
    let before=tex::generate_atlas();let mut after=before.clone();apply_pack_to_atlas(&pack,&mut after);
    let stride=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;let at=tex::TILE_TIPPED_ARROW_FIRST as usize*stride;
    assert_eq!(before[..at],after[..at]);let layer=tex::TILE_TIPPED_ARROW_FIRST+crate::tipped_arrow::color_index(d.kind).unwrap();
    assert_eq!(&after[layer as usize*stride..layer as usize*stride+4],&expected);
    let hand=crate::viewmodel::SpriteAtlas::com_pacote(&after,Some(&pack));
    for d in crate::item::ItemRegistry::new().all().iter().filter(|d|crate::tipped_arrow::definition(d.id).is_some()){assert!(!hand.itens[&d.id].malha.is_empty());}
    println!("TIPPED_ART_OK head_tinted=1 base_original=1 prefix_exact=1 inventory=1 creative=1 drop=1");
}


#[cfg(test)]
#[test]
fn stray_local_two_sheets_preserve_prior(){
    let root=std::env::temp_dir().join(format!("tc-stray-art-{}",std::process::id()));
    struct Remove(std::path::PathBuf);impl Drop for Remove{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Remove(root.clone());
    let folder=root.join("assets/minecraft/textures/entity/skeleton");std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("stray.png"),[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    std::fs::write(folder.join("stray_overlay.png"),[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,16,225,218,242,31,0,2,218,1,210,197,109,193,73,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    let pack=load_from_path(&root).unwrap();let before=tex::generate_atlas();let mut after=before.clone();apply_pack_to_atlas(&pack,&mut after);
    let stride=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;let at=tex::TILE_STRAY_BODY as usize*stride;
    assert_eq!(before[..at],after[..at]);assert_eq!(&after[at..at+4],&[80,120,40,255]);assert_eq!(&after[at+stride..at+stride+4],&[20,10,180,255]);
    println!("STRAY_ART_OK sheets=2 prefix_exact=1 distinct=1");
}


#[cfg(test)]
#[test]
fn lingering_local_bottle_particle_frames_and_atlas(){
    let root=std::env::temp_dir().join(format!("tc-lingering-art-{}",std::process::id()));
    struct Remove(std::path::PathBuf);impl Drop for Remove{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Remove(root.clone());
    let folder=root.join("assets/minecraft/textures/item");std::fs::create_dir_all(&folder).unwrap();
    let overlay=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,2,0,0,0,2,8,6,0,0,0,114,182,13,36,0,0,0,16,73,68,65,84,120,156,99,248,15,4,12,32,0,99,0,0,87,186,7,249,172,152,168,44,0,0,0,0,73,69,78,68,174,66,96,130u8];let body=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,2,0,0,0,2,8,6,0,0,0,114,182,13,36,0,0,0,18,73,68,65,84,120,156,99,96,0,130,128,10,141,255,12,48,6,0,25,103,3,223,21,85,135,223,0,0,0,0,73,69,78,68,174,66,96,130u8];
    std::fs::write(folder.join("potion_overlay.png"),overlay).unwrap();std::fs::write(folder.join("lingering_potion.png"),body).unwrap();
    let particles=root.join("assets/minecraft/textures/particle");std::fs::create_dir_all(&particles).unwrap();
    for i in 0..8{std::fs::write(particles.join(format!("effect_{i}.png")),overlay).unwrap();}
    let pack=load_from_path(&root).unwrap();assert!(pack.lingering_particles_present());
    let item=crate::lingering::ids().find(|&i|crate::lingering::effect(i).is_some_and(|(k,_,ticks)|k==crate::alchemy::EffectKind::Slowness&&ticks==450)).unwrap();
    let name=crate::lingering::name(item).unwrap();let icon=pack.item_icon(name).unwrap();
    assert_eq!(icon.pixel(0,0),[139,175,224,255]);assert_eq!(icon.pixel(15,0),[80,120,40,255]);
    assert!(pack.inventory_model_sprite(name).is_some());assert!(pack.creative_model_sprite(name).is_some());assert!(pack.drop_icons.iter().any(|(id,_)|*id==item));
    // The potion_overlay fixture also supplies an ORIGINAL overlay to
    // existing potion specs; compare with same pack minus lingering
    // bottle and particles, rather than blank atlas.
    let before=tex::generate_atlas();let mut after=before.clone();apply_pack_to_atlas(&pack,&mut after);
    std::fs::remove_file(folder.join("lingering_potion.png")).unwrap();
    std::fs::remove_file(particles.join("effect_0.png")).unwrap();
    let old=load_from_path(&root).unwrap();assert!(!old.lingering_particles_present());assert!(old.item_icon(name).is_none());
    let mut earlier=before.clone();apply_pack_to_atlas(&old,&mut earlier);
    let at=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize*tex::TILE_LINGERING_FIRST as usize;
    assert_eq!(earlier[..at],after[..at]);
    let hand=crate::viewmodel::SpriteAtlas::com_pacote(&after,Some(&pack));
    for id in crate::lingering::ids(){assert!(!hand.itens[&id].malha.is_empty());}
    println!("LINGERING_ART_OK bottle=1 effect_frames=8 missing_fail_closed=1 prefix_exact=1");
}

#[cfg(test)]
pub(crate) mod end_portal_starfield_tests {
    use super::*;

    /// Folha de estrelas sintética (sem asset de terceiros): fundo
    /// preto TRANSPARENTE com pontos brancos — o alpha da folha não
    /// pode vazar para o tile, porque no vanilla a soma das camadas
    /// é aditiva em RGB e a saída é opaca.
    fn synthetic_stars(size: u32) -> Image {
        let mut rgba = vec![0u8; (size * size * 4) as usize];
        for y in 0..size {
            for x in 0..size {
                if x % 16 == 3 && y % 16 == 5 {
                    let o = ((y * size + x) * 4) as usize;
                    rgba[o..o + 4].copy_from_slice(&[255, 255, 255, 255]);
                }
            }
        }
        Image { width: size, height: size, rgba }
    }

    fn png_bytes(image: &Image) -> Vec<u8> {
        fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend(name);
            out.extend(data);
            out.extend(crc32(&out[start..]).to_be_bytes());
        }
        let mut raw = Vec::new();
        for y in 0..image.height {
            raw.push(0);
            let start = (y * image.width * 4) as usize;
            raw.extend_from_slice(&image.rgba[start..start + (image.width * 4) as usize]);
        }
        assert!(raw.len() <= u16::MAX as usize, "fixture cabe num bloco stored");
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &raw {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        let mut idat = vec![0x78, 0x01, 0x01];
        idat.extend((raw.len() as u16).to_le_bytes());
        idat.extend((!(raw.len() as u16)).to_le_bytes());
        idat.extend(&raw);
        idat.extend(((b << 16) | a).to_be_bytes());
        let mut ihdr = Vec::new();
        ihdr.extend(image.width.to_be_bytes());
        ihdr.extend(image.height.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &idat);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    #[cfg(feature="qa-end-local-sky")]
    #[test]
    fn end_sky_local_sheet_native_only_missing_or_invalid_refused(){
        let dir=std::env::temp_dir().join(format!("tc-end-sky-local-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(dir.clone());
        let path=dir.join(texture_rel("environment/end_sky"));std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        assert!(local_end_sky(&dir).is_none());
        let image=Image{width:16,height:16,rgba:[101,23,89,255].repeat(256)};
        let raw=png_bytes(&image);std::fs::write(&path,&raw).unwrap();assert_eq!(local_end_sky(&dir),Some(image));
        assert_eq!(std::fs::read(&path).unwrap(),raw);
        std::fs::write(&path,png_bytes(&Image{width:16,height:8,rgba:[0,0,0,255].repeat(128)})).unwrap();assert!(local_end_sky(&dir).is_none());
        std::fs::write(&path,b"invalid PNG").unwrap();assert!(local_end_sky(&dir).is_none());
        println!("END_SKY_LOCAL_SHEET_OK exact_texels=256 no_write=1 missing_refused=1 nonsquare_refused=1 invalid_refused=1");
    }

    // Synthetic opaque colors and independently specified boxes exercise
    // the actual local PNG/JSON readers, not an external resource pack.
    pub(crate) fn end_frame_fixture(root:&std::path::Path) {
        let write=|path:&str,bytes:&[u8]| {
            let p=root.join(path);std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p,bytes).unwrap();
        };
        for (path,color) in [
            ("block/end_portal_frame_side",[215,30,50,255]),
            ("block/end_portal_frame_top",[40,185,70,255]),
            ("block/end_portal_frame_eye",[235,215,40,255]),
            ("block/end_stone",[60,70,200,255]),
            ("item/ender_eye",[160,10,170,255]),
        ] {
            let image=Image{width:16,height:16,rgba:color.repeat(16*16)};
            write(&texture_rel(path),&png_bytes(&image));
        }
        write(&texture_rel("entity/end_portal"),&png_bytes(&synthetic_stars(64)));
        write("assets/minecraft/lang/pt_br.json",r#"{"block.minecraft.end_portal_frame":"Moldura sintetica"}"#.as_bytes());
        write("assets/minecraft/blockstates/end_portal_frame.json",br#"{"variants":{"eye=false,facing=south":{"model":"minecraft:block/end_portal_frame"},"eye=true,facing=south":{"model":"minecraft:block/end_portal_frame_filled"}}}"#);
        let base=r##"{"from":[0,0,0],"to":[16,13,16],"faces":{"up":{"texture":"#top"},"down":{"texture":"#bottom"},"north":{"texture":"#side"},"south":{"texture":"#side"},"west":{"texture":"#side"},"east":{"texture":"#side"}}}"##;
        let insert=r##"{"from":[4,13,4],"to":[12,16,12],"faces":{"up":{"texture":"#eye"},"north":{"texture":"#eye"},"south":{"texture":"#eye"},"west":{"texture":"#eye"},"east":{"texture":"#eye"}}}"##;
        let textures=r##"{"top":"minecraft:block/end_portal_frame_top","bottom":"minecraft:block/end_stone","side":"minecraft:block/end_portal_frame_side","eye":"minecraft:block/end_portal_frame_eye"}"##;
        for (name,elements) in [("end_portal_frame",base.to_owned()),("end_portal_frame_filled",format!("{base},{insert}"))] {
            let json=format!(r#"{{"textures":{textures},"elements":[{elements}]}}"#);
            write(&format!("assets/minecraft/models/block/{name}.json"),json.as_bytes());
        }
        write("assets/minecraft/models/item/end_portal_frame.json",br#"{"parent":"minecraft:block/end_portal_frame"}"#);
    }

    #[test]
    fn end_frame_local_art_and_actual_world_mesh() {
        use crate::{block::{BlockRegistry,FINAL_FRAME,FINAL_FRAME_EYE,AIR},chunk::{Chunk,ChunkPos},meshing::mesh_chunk_with_models};
        let root=std::env::temp_dir().join(format!("tc-end-frame-art-{}",std::process::id()));
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        let _clean=Cleanup(root.clone());
        end_frame_fixture(&root);
        let pack=load_from_path(&root).unwrap();
        let data=crate::vanilla_data::load_from_path(&root).unwrap();
        assert_eq!(tile_for_texture_path("block/end_portal_frame_top"),Some(tex::TILE_END_PORTAL_FRAME_TOP));
        assert_eq!(tile_for_texture_path("block/end_portal_frame_side"),Some(tex::TILE_FINAL_FRAME));
        assert_eq!(tile_for_texture_path("block/end_portal_frame_eye"),Some(tex::TILE_FINAL_FRAME_EYE));
        assert_eq!(tile_for_texture_path("block/end_stone"),Some(tex::TILE_VOID_STONE));
        let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
        let n=(tex::TILE_SIZE*tex::TILE_SIZE*4) as usize;
        for (id,color) in [(tex::TILE_FINAL_FRAME,[215,30,50,255]),
            (tex::TILE_END_PORTAL_FRAME_TOP,[40,185,70,255]),
            (tex::TILE_FINAL_FRAME_EYE,[235,215,40,255]),(tex::TILE_VOID_STONE,[60,70,200,255])] {
            assert!(atlas[id as usize*n..(id as usize+1)*n].chunks_exact(4).all(|p|p==color));
        }
        let star=pack.tile(tex::TILE_FINAL_PORTAL).unwrap();
        assert_eq!(star,&compose_end_portal_tile(&synthetic_stars(64),None));
        assert!(star.rgba.chunks_exact(4).all(|px|px[3]==255));
        let registry=BlockRegistry::new();
        for (id,has_eye) in [(FINAL_FRAME,false),(FINAL_FRAME_EYE,true)] {
            assert!(data.models.has_model(id), "fixture should load local world model");
            let mut ch=Chunk::new(ChunkPos::new(0,0));ch.set(2,16,2,id);
            for models in [Some(&data.models),None] {
                let mesh=mesh_chunk_with_models(&ch,&registry,|_|AIR,|_|(15,0),models);
                assert!(mesh.transparent_vertices.is_empty());
                assert!(!mesh.vertices.is_empty());
                let mut top=0;let mut sides=0;let mut bottom=0;let mut insert=0;
                for q in mesh.vertices.chunks_exact(4) {
                    let tile=q[0].tile as u16;let normal=q[0].normal;
                    assert!(q.iter().all(|v|v.tile as u16==tile && v.color[3]==1.0));
                    match tile {
                        tex::TILE_END_PORTAL_FRAME_TOP=>{assert_eq!(normal,[0.,1.,0.]);assert!(q.iter().all(|v|v.position[1]==16.+13./16.));top+=1;}
                        tex::TILE_FINAL_FRAME=>{assert_eq!(normal[1],0.);assert!(q.iter().all(|v|v.position[1]<=16.+13./16.));sides+=1;}
                        tex::TILE_VOID_STONE=>{assert_eq!(normal,[0.,-1.,0.]);bottom+=1;}
                        tex::TILE_FINAL_FRAME_EYE=>{assert!(has_eye);assert!(normal[1]>=0.);assert!(q.iter().all(|v| (2.25..=2.75).contains(&v.position[0])&&(2.25..=2.75).contains(&v.position[2])&&((16.+13./16.)..=17.).contains(&v.position[1])));insert+=1;}
                        x=>panic!("frame sampled foreign tile {x}"),
                    }
                }
                assert_eq!((top,sides,bottom,insert),(1,4,1,if has_eye{5}else{0}));
            }
        }
        assert!(pack.inventory_model_sprite("moldura do portal final").is_some());
        assert!(pack.creative_model_sprite("moldura do portal final").is_some());
        // A partial pack missing the insert must not alias the base top to its tile.
        std::fs::remove_file(root.join(texture_rel("block/end_portal_frame_eye"))).unwrap();
        let partial=load_from_path(&root).unwrap();
        assert!(partial.tile(tex::TILE_FINAL_FRAME_EYE).is_none());
        assert_eq!(partial.tile(tex::TILE_END_PORTAL_FRAME_TOP).unwrap().pixel(0,0),[40,185,70,255]);
        println!("END_FRAME_ART_OK local_models=2 fallback=2 sides=4 top=1 bottom=1 eye=5 inventory=1 creative=1 missing_eye_disjoint=1 starfield_exact=1");
    }

    #[test]
    fn portal_do_end_compoe_starfield_opaco_em_vez_da_folha_crua() {
        let stars = synthetic_stars(256);
        let sky = Image {
            width: 16,
            height: 16,
            rgba: [10, 20, 30, 255].repeat(16 * 16),
        };
        let tile = compose_end_portal_tile(&stars, Some(&sky));
        assert_eq!((tile.width, tile.height), (tex::TILE_SIZE, tex::TILE_SIZE));
        // Saída opaca, mesmo com o fundo da folha transparente.
        assert!(tile.rgba.chunks_exact(4).all(|px| px[3] == 255));
        // Fundo escuro (céu tingido pela camada 0) e estrelas
        // coloridas das camadas somadas: nem preto chapado, nem a
        // folha crua reduzida por média de caixa.
        let brightest = tile
            .rgba
            .chunks_exact(4)
            .map(|px| *px[..3].iter().max().unwrap())
            .max()
            .unwrap();
        let dark = tile
            .rgba
            .chunks_exact(4)
            .filter(|px| px[..3].iter().all(|&c| c <= 16))
            .count();
        let colored = tile
            .rgba
            .chunks_exact(4)
            .filter(|px| px[1] >= 50 && px[1] > px[0])
            .count();
        assert!(brightest >= 90, "camada mais clara soma verde forte: {brightest}");
        assert!(dark > 0, "fundo do starfield continua escuro");
        assert!(colored >= 8, "estrelas teal/verde das camadas: {colored}");
        assert_ne!(tile, stars.scaled(tex::TILE_SIZE, tex::TILE_SIZE));
        // Bake determinístico (tempo congelado).
        assert_eq!(tile, compose_end_portal_tile(&stars, Some(&sky)));
        // Sem end_sky no pacote: fundo preto, estrelas iguais.
        let sem_ceu = compose_end_portal_tile(&stars, None);
        assert!(sem_ceu.rgba.chunks_exact(4).all(|px| px[3] == 255));
        assert!(sem_ceu.rgba.chunks_exact(4).any(|px| px[1] >= 50));
        println!(
            "END_PORTAL_STARFIELD_OK brightest={brightest} dark={dark} colored={colored} opaque=4096"
        );
    }

    #[test]
    fn pacote_com_folha_do_portal_carrega_tile_composto() {
        let root = std::env::temp_dir()
            .join(format!("techcraft-end-portal-{}", std::process::id()));
        struct Remove(std::path::PathBuf);
        impl Drop for Remove {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _clean = Remove(root.clone());
        let stars_file = root.join(texture_rel("entity/end_portal"));
        std::fs::create_dir_all(stars_file.parent().unwrap()).unwrap();
        std::fs::write(&stars_file, png_bytes(&synthetic_stars(64))).unwrap();
        let pack = load_from_path(&root).unwrap();
        let tile = pack.tile(tex::TILE_FINAL_PORTAL).unwrap();
        assert_eq!((tile.width, tile.height), (tex::TILE_SIZE, tex::TILE_SIZE));
        assert!(tile.rgba.chunks_exact(4).all(|px| px[3] == 255));
        assert!(tile.rgba.chunks_exact(4).any(|px| px[1] >= 50 && px[1] > px[0]));
        assert!(!pack.report.tiles_missing.iter().any(|p| p == "entity/end_portal"));
        // O bloco também é opaco: nada de ver através da lâmina.
        let registry = crate::block::BlockRegistry::new();
        assert_eq!(registry.get(crate::block::FINAL_PORTAL).alpha, 1.0);
        assert_eq!(registry.get(crate::block::END_GATEWAY).alpha, 1.0);
        println!("END_PORTAL_PACK_OK tile=64x64 opaque=1 alpha_bloco=1");
    }
}

#[cfg(test)]
#[test]
fn allay_axolotl_goat_local_sheets_items_and_fallback() {
    // Folhas sintéticas próprias (nenhum asset de terceiros):
    // fundo preto opaco e um retângulo de cor única exatamente em
    // cada recorte esperado — se o recorte andar, a cor some.
    fn png(image: &Image) -> Vec<u8> {
        fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend(name);
            out.extend(data);
            out.extend(crc32(&out[start..]).to_be_bytes());
        }
        let mut raw = Vec::new();
        for y in 0..image.height {
            raw.push(0);
            let start = (y * image.width * 4) as usize;
            raw.extend_from_slice(&image.rgba[start..start + (image.width * 4) as usize]);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &raw {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        let mut idat = vec![0x78, 0x01, 0x01];
        idat.extend((raw.len() as u16).to_le_bytes());
        idat.extend((!(raw.len() as u16)).to_le_bytes());
        idat.extend(&raw);
        idat.extend(((b << 16) | a).to_be_bytes());
        let mut ihdr = Vec::new();
        ihdr.extend(image.width.to_be_bytes());
        ihdr.extend(image.height.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &idat);
        chunk(&mut out, b"IEND", &[]);
        out
    }
    fn sheet(size: u32, rects: &[(u32, u32, u32, u32, [u8; 4])]) -> Image {
        let mut image = Image {
            width: size,
            height: size,
            rgba: [0, 0, 0, 255].repeat((size * size) as usize),
        };
        for &(x0, y0, w, h, rgba) in rects {
            for y in y0..y0 + h {
                for x in x0..x0 + w {
                    let o = ((y * size + x) * 4) as usize;
                    image.rgba[o..o + 4].copy_from_slice(&rgba);
                }
            }
        }
        image
    }
    // Faixa e atlas não se deslocam.
    assert_eq!(tex::TILE_ALLAY_BODY, (1090+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(tex::TILE_RESTANTES2_LAST, (1098+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(tex::TILE_SMITHING_TABLE_TOP, (1099+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(tex::TILE_FERRARIA_LAST, (1143+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(tex::TILE_CANDLE_COLORED_FIRST, (1144+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(tex::TILE_VELA_CORDA_LAST, (1171+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(tex::TILE_PALE_STRIPPED_SIDE, (1172+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(tex::TILE_JARDIM_PALIDO_LAST, (1187+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(tex::atlas_layers(), (1300+crate::texture::ATLAS_PROFILE_OFFSET) as u32+crate::texture::SPECIES_LOG_END_LAYERS as u32+crate::texture::qa_atlas_extra()+crate::texture::END_CHORUS_EXTRA+crate::texture::COMMON_COMPOSTER_EXTRA+crate::texture::LILY_PAD_EXTRA+crate::texture::VINE_EXTRA); // +8 faixa Cidade Ancestral QA (1251..=1258)

    let root = std::env::temp_dir()
        .join(format!("techcraft-restantes2-art-{}", std::process::id()));
    struct Remove(std::path::PathBuf);
    impl Drop for Remove {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _clean = Remove(root.clone());
    let files: [(&str, Image); 5] = [
        ("entity/allay/allay", sheet(32, &[
            (2, 12, 3, 2, [200, 30, 30, 255]),
            (5, 5, 5, 5, [30, 200, 30, 255]),
            (0, 18, 10, 5, [30, 30, 200, 160]),
        ])),
        ("entity/axolotl/axolotl_lucy", sheet(64, &[
            (0, 21, 10, 4, [200, 30, 200, 255]),
            (4, 6, 10, 5, [30, 200, 200, 255]),
        ])),
        ("entity/goat/goat", sheet(64, &[
            (26, 17, 16, 11, [200, 200, 30, 255]),
            (44, 55, 5, 8, [200, 120, 30, 255]),
        ])),
        ("item/goat_horn", sheet(16, &[(0, 0, 16, 16, [150, 130, 90, 255])])),
        ("item/axolotl_bucket", sheet(16, &[(0, 0, 16, 16, [230, 150, 180, 255])])),
    ];
    for (path, image) in &files {
        let file = root.join(texture_rel(path));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, png(image)).unwrap();
    }
    let pack = load_from_path(&root).unwrap();
    for (tile, rgba) in [
        (tex::TILE_ALLAY_BODY, [200, 30, 30, 255]),
        (tex::TILE_ALLAY_FACE, [30, 200, 30, 255]),
        (tex::TILE_ALLAY_WING, [30, 30, 200, 160]),
        (tex::TILE_AXOLOTL_BODY, [200, 30, 200, 255]),
        (tex::TILE_AXOLOTL_FACE, [30, 200, 200, 255]),
        (tex::TILE_GOAT_BODY, [200, 200, 30, 255]),
        (tex::TILE_GOAT_FACE, [200, 120, 30, 255]),
        (tex::TILE_GOAT_HORN, [150, 130, 90, 255]),
        (tex::TILE_AXOLOTL_BUCKET, [230, 150, 180, 255]),
    ] {
        let image = pack.tile(tile).unwrap_or_else(|| panic!("tile {tile} sem override"));
        assert_eq!(image.pixel(0, 0), rgba, "tile {tile}");
        assert_eq!(image.pixel(32, 32), rgba, "tile {tile} centro");
    }
    // Ícone de slot e arte do drop dos dois itens, como os baldes.
    for (id, name, rgba) in [
        (crate::item::ITEM_GOAT_HORN, "chifre de cabra", [150, 130, 90, 255]),
        (crate::item::ITEM_AXOLOTL_BUCKET, "balde de axolote", [230, 150, 180, 255]),
    ] {
        assert_eq!(pack.item_icon(name).unwrap().pixel(0, 0), rgba);
        assert_eq!(
            pack.drop_icons.iter().find(|(i, _)| *i == id).unwrap().1.pixel(0, 0),
            rgba
        );
    }
    // Resolvedor de modelos: primeira spec do caminho (corpo).
    assert_eq!(tile_for_texture_path("entity/allay/allay"), Some(tex::TILE_ALLAY_BODY));
    assert_eq!(
        tile_for_texture_path("entity/axolotl/axolotl_lucy"),
        Some(tex::TILE_AXOLOTL_BODY)
    );
    assert_eq!(tile_for_texture_path("entity/goat/goat"), Some(tex::TILE_GOAT_BODY));
    assert_eq!(tile_for_texture_path("item/goat_horn"), Some(tex::TILE_GOAT_HORN));
    assert_eq!(
        tile_for_texture_path("item/axolotl_bucket"),
        Some(tex::TILE_AXOLOTL_BUCKET)
    );
    // Atlas: prefixo anterior intacto, faixa substituída.
    let bytes = (tex::TILE_SIZE * tex::TILE_SIZE * 4) as usize;
    let mut atlas = tex::generate_atlas();
    let prefix = atlas[..tex::TILE_ALLAY_BODY as usize * bytes].to_vec();
    apply_pack_to_atlas(&pack, &mut atlas);
    assert_eq!(&atlas[..tex::TILE_ALLAY_BODY as usize * bytes], &prefix);
    assert_eq!(
        &atlas[tex::TILE_ALLAY_FACE as usize * bytes..tex::TILE_ALLAY_FACE as usize * bytes + 4],
        &[30, 200, 30, 255]
    );
    // Sem os arquivos no pacote: nenhum override, procedural fica.
    let empty = root.join("vazio");
    std::fs::create_dir_all(&empty).unwrap();
    let pack = load_from_path(&empty).unwrap();
    for tile in tex::TILE_ALLAY_BODY..=tex::TILE_RESTANTES2_LAST {
        assert!(pack.tile(tile).is_none(), "tile {tile} deveria cair no procedural");
    }
    let mut atlas = tex::generate_atlas();
    let faixa = atlas[tex::TILE_ALLAY_BODY as usize * bytes..].to_vec();
    apply_pack_to_atlas(&pack, &mut atlas);
    assert_eq!(&atlas[tex::TILE_ALLAY_BODY as usize * bytes..], &faixa);
    println!("RESTANTES2_LOCAL_ART_OK tiles=9 icons=2 drops=2 fallback=1 atlas=1193");
}

#[cfg(test)]
#[test]
fn local_log_end_grain_scope_and_prefix() {
    use crate::block::{BlockRegistry,LOG,SPRUCE_LOG,JUNGLE_LOG,ACACIA_LOG,DARK_OAK_LOG};
    let blocks=BlockRegistry::new();
    let n=(tex::TILE_SIZE*tex::TILE_SIZE*4) as usize;
    let prefix=(tex::TILE_CONDUTOR_LAST as usize+1)*n;
    let before=tex::generate_atlas();
    let base_end=prefix+(tex::SPECIES_LOG_END_LAYERS as usize+2+tex::END_CHORUS_EXTRA as usize+tex::COMMON_COMPOSTER_EXTRA as usize+tex::LILY_PAD_EXTRA as usize+tex::VINE_EXTRA as usize)*n; // +2 porta de ferro
    assert_eq!(base_end,tex::ATLAS_LAYERS as usize*n);
    assert_eq!(before.len(),tex::atlas_layers() as usize*n);
    assert_eq!(before.len()-base_end,tex::qa_atlas_extra() as usize*n);
    let mut fnv=0xcbf29ce484222325u64;
    for &byte in &before[..prefix] {fnv=(fnv^u64::from(byte)).wrapping_mul(0x100000001b3);}
    assert_eq!(blocks.get(LOG).face_tile(1),tex::TILE_LOG_TOP);
    assert_eq!(blocks.get(SPRUCE_LOG).face_tile(1),tex::TILE_SPRUCE_LOG_TOP);
    assert_eq!(blocks.get(DARK_OAK_LOG).face_tile(1),tex::TILE_DARK_OAK_LOG_TOP);
    for (id,side,top) in [(JUNGLE_LOG,tex::TILE_JUNGLE_LOG_SIDE,tex::TILE_JUNGLE_LOG_TOP),(ACACIA_LOG,tex::TILE_ACACIA_LOG_SIDE,tex::TILE_ACACIA_LOG_TOP)] {
        let d=blocks.get(id);assert_eq!(d.tiles,[top,side,top]);
    }
    let root=std::env::temp_dir().join(format!("tc-log-ends-local-{}",std::process::id()));
    struct Remove(std::path::PathBuf);impl Drop for Remove {fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Remove(root.clone());
    let jungle: &[u8]=&[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 16, 140, 157, 253, 31, 0, 3, 149, 2, 9, 68, 7, 233, 160, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];let acacia: &[u8]=&[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 184, 101, 43, 241, 31, 0, 5, 83, 2, 47, 221, 96, 17, 178, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];
    for (name,png) in [("jungle_log_top",jungle),("acacia_log_top",acacia)] {
        let path=root.join(format!("assets/minecraft/textures/block/{name}.png"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(path,png).unwrap();
    }
    let pack=load_from_path(&root).unwrap();let mut after=before.clone();apply_pack_to_atlas(&pack,&mut after);
    assert_eq!(&before[..prefix],&after[..prefix]);
    assert_eq!(&before[base_end..],&after[base_end..]);
    let mut procedural=before.clone();apply_pack_for_terrain_ab(&pack,&mut procedural,true);assert_eq!(procedural,before);
    if cfg!(feature="qa-local-log-ends") {
        assert_ne!(tex::TILE_JUNGLE_LOG_TOP,tex::TILE_ACACIA_LOG_TOP);
        assert_eq!(tex::TILE_JUNGLE_LOG_TOP,tex::TILE_CONDUTOR_LAST+1);
        assert_eq!(tex::TILE_ACACIA_LOG_TOP,tex::TILE_CONDUTOR_LAST+2);
        for (tile,color) in [(tex::TILE_JUNGLE_LOG_TOP,[17,93,155,255]),(tex::TILE_ACACIA_LOG_TOP,[218,61,24,255])] {
            let start=tile as usize*n;assert!(after[start..start+n].chunks_exact(4).all(|v|v==color));
        }
    }else{assert_eq!(after,before);assert_eq!(tex::TILE_JUNGLE_LOG_TOP,tex::TILE_LOG_TOP);assert_eq!(tex::TILE_ACACIA_LOG_TOP,tex::TILE_LOG_TOP);}
    println!("LOG_END_PREFIX_OK bytes={prefix} fnv={fnv:016x} added={}",tex::SPECIES_LOG_END_LAYERS);
}

#[cfg(all(test,feature="qa-lily-pad"))]
#[test]
fn lily_pad_local_distinct_block_and_item_paths(){
    use crate::item::ITEM_LILY_PAD;
    let tmp=std::env::temp_dir().join(format!("tc-lily-pad-art-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(tmp.clone());
    let block=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    let item=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,208,8,168,248,15,0,3,132,1,240,105,106,22,91,0,0,0,0,73,69,78,68,174,66,96,130u8];
    for (asset,data) in [("block/lily_pad",block),("item/lily_pad",item)]{
        let p=tmp.join(texture_rel(asset));std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,data).unwrap();
    }
    let pack=load_from_path(&tmp).unwrap();let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);let n=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    let index=tex::TILE_LILY_PAD as usize*n;assert_eq!(&atlas[index..index+4],&[80,120,40,255]);
    let rgba=[40,80,120,255];assert_eq!(pack.item_icon("nenufar").unwrap().pixel(0,0),rgba);
    assert_eq!(pack.inventory_model_sprite("nenufar").unwrap().rects[0].color,rgba);
    assert_eq!(pack.creative_model_sprite("nenufar").unwrap().rects[0].color,rgba);
    assert_eq!(pack.drop_icons.iter().find(|(id,_)|*id==ITEM_LILY_PAD).unwrap().1.pixel(0,0),rgba);
    let hand=crate::viewmodel::SpriteAtlas::com_pacote(&atlas,Some(&pack));let sprite=hand.itens.get(&ITEM_LILY_PAD).unwrap();
    assert_eq!(sprite.categoria,crate::viewmodel::Categoria::Plano);
    println!("LILY_PAD_ART_OK distinct_world_item=1 inventory=1 creative=1 hotbar=1 ground=1 hand=1 synthetic=1");
}

#[cfg(all(test,feature="qa-vine-native"))]
#[test]
fn vine_native_local_world_and_flat_icon_tinted(){
    use crate::item::ITEM_VINE;
    let tmp=std::env::temp_dir().join(format!("tc-vine-art-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(tmp.clone());
    let block=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    let item=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,208,8,168,248,15,0,3,132,1,240,105,106,22,91,0,0,0,0,73,69,78,68,174,66,96,130u8];
    for(asset,data)in [("block/vine",block),("item/vine",item)]{let p=tmp.join(texture_rel(asset));std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,data).unwrap();}
    let tint=|rgb:[u8;3]|[(rgb[0]as u16*TINT_FOLIAGE[0]as u16/255)as u8,(rgb[1]as u16*TINT_FOLIAGE[1]as u16/255)as u8,(rgb[2]as u16*TINT_FOLIAGE[2]as u16/255)as u8,255];
    let pack=load_from_path(&tmp).unwrap();let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let stride=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;let at=tex::TILE_VINE as usize*stride;
    assert_eq!(&atlas[at..at+4],&tint([80,120,40]));
    let rgba=tint([40,80,120]);assert_eq!(pack.item_icon("trepadeira").unwrap().pixel(0,0),rgba);
    assert_eq!(pack.inventory_model_sprite("trepadeira").unwrap().rects[0].color,rgba);
    assert_eq!(pack.creative_model_sprite("trepadeira").unwrap().rects[0].color,rgba);
    assert_eq!(pack.drop_icons.iter().find(|(id,_)|*id==ITEM_VINE).unwrap().1.pixel(0,0),rgba);
    let hand=crate::viewmodel::SpriteAtlas::com_pacote(&atlas,Some(&pack));assert_eq!(hand.itens[&ITEM_VINE].categoria,crate::viewmodel::Categoria::Plano);
    println!("VINE_NATIVE_LOCAL_ART_OK world=1 item=1 tint=1 inventory=1 creative=1 ground=1 hand=1 synthetic=1");
}

#[cfg(all(test,feature="qa-hay-native"))]
#[test]
fn hay_native_local_caps_and_sides(){
    let tmp=std::env::temp_dir().join(format!("tc-hay-art-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(tmp.clone());
    // Authored uniform one-pixel synthetic fixtures, intentionally unrelated to client art.
    let top=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    let side=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,208,8,168,248,15,0,3,132,1,240,105,106,22,91,0,0,0,0,73,69,78,68,174,66,96,130u8];
    for(asset,data)in [("block/hay_block_top",top),("block/hay_block_side",side)]{let p=tmp.join(texture_rel(asset));std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,data).unwrap();}
    let pack=load_from_path(&tmp).unwrap();let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let stride=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    for (tile,rgba) in [(crate::hay_native::TOP,[80,120,40,255]),(tex::TILE_STRAW,[40,80,120,255])]{
        let start=usize::from(tile)*stride;assert!(atlas[start..start+stride].chunks_exact(4).all(|p|p==rgba));
    }
    println!("HAY_NATIVE_LOCAL_ART_OK top=1 side=1 distinct=1 synthetic=1");
}

// Five authorized local variant sheets, all or none. No downloads or
// archive extraction; never retain the original client art in the repo.
#[cfg(feature="qa-parrot-visual")]
pub(crate) const PARROT_SHEETS:[&str;5]=["parrot_red_blue","parrot_blue","parrot_green","parrot_yellow_blue","parrot_grey"];
#[cfg(feature="qa-parrot-visual")]
pub(crate) fn load_local_parrot_sheets(path:&Path)->Result<[Image;5],String>{
    let source=Source::open(path)?;parrot_sheets_from_source(&source)
}
#[cfg(feature="qa-parrot-visual")]
fn parrot_sheets_from_source(source:&Source)->Result<[Image;5],String>{
    let mut rows=Vec::with_capacity(5);
    for name in PARROT_SHEETS{
        let key=format!("assets/minecraft/textures/entity/parrot/{name}.png");
        let raw=source.read_exact_capped(&key,256*1024).ok_or_else(||format!("folha local de papagaio ausente: {name}"))?;
        let img=decode_png_capped(&raw,128,64*1024)?;
        if img.width!=img.height||!matches!(img.width,32|64){return Err(format!("folha papagaio incompatível: {name}"));}
        let img=img.scaled_nearest(64,64);
        if img.rgba.chunks_exact(4).filter(|p|p[3]>=128).count()<128{return Err(format!("folha papagaio vazia: {name}"));}
        rows.push(img);
    }
    rows.try_into().map_err(|_|"cinco folhas obrigatórias".into())
}
#[cfg(feature="qa-parrot-visual")]
pub(crate) fn fallback_parrot_sheets()->[Image;5]{
    let palettes=[
        ([172u8,55,43],[43u8,87,153]),([57,90,172],[51,145,183]),([54,146,70],[145,177,76]),
        ([208,162,45],[45,119,158]),([128,130,136],[84,87,102]),
    ];
    std::array::from_fn(|i|{
        let(main,accent)=palettes[i];let mut rgba=Vec::with_capacity(32*32*4);
        for y in 0..32u32{for x in 0..32u32{
            let wing=x>=19&&y>=8&&y<17;let tail=x>=22&&y<7;
            let beak=(11..16).contains(&x)&&(7..10).contains(&y);
            let feet=(14..19).contains(&x)&&(18..22).contains(&y);
            let eye=(x==6||x==10)&&(y==4||y==5);
            let color=if eye{[26,30,35]}else if beak{[58,50,45]}else if feet{[112,92,76]}else if wing||tail{accent}else{main};
            let noise=((x*17^y*31^(i as u32*13))%13)as i16-6;
            rgba.extend([0,1,2].map(|k|(i16::from(color[k])+noise).clamp(0,255)as u8));rgba.push(255);
        }}
        Image{width:32,height:32,rgba}.scaled_nearest(64,64)
    })
}
#[cfg(all(test,feature="qa-parrot-visual"))]
#[test]
fn parrot_fallback_sheets_distinct_and_dimensional(){
    let sheets=fallback_parrot_sheets();
    for s in &sheets{assert_eq!((s.width,s.height,s.rgba.len()),(64,64,64*64*4));assert!(s.rgba.chunks_exact(4).all(|p|p[3]==255));}
    for a in 0..5{for b in a+1..5{assert_ne!(sheets[a].rgba,sheets[b].rgba);}}
    assert_eq!(PARROT_SHEETS.len(),5);
    println!("PARROT_VISUAL_SHEETS_OK original_fallback5=1 exact64=1 variant_distinct=1 no_media_embedded=1");
}

#[cfg(all(test,feature="qa-parrot-visual"))]
#[test]
fn parrot_local_five_synthetic_sheets_strict(){
    fn png_bytes(image: &Image) -> Vec<u8> {
        fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend(name);
            out.extend(data);
            out.extend(crc32(&out[start..]).to_be_bytes());
        }
        let mut raw = Vec::new();
        for y in 0..image.height {
            raw.push(0);
            let start = (y * image.width * 4) as usize;
            raw.extend_from_slice(&image.rgba[start..start + (image.width * 4) as usize]);
        }
        assert!(raw.len() <= u16::MAX as usize, "fixture cabe num bloco stored");
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &raw {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        let mut idat = vec![0x78, 0x01, 0x01];
        idat.extend((raw.len() as u16).to_le_bytes());
        idat.extend((!(raw.len() as u16)).to_le_bytes());
        idat.extend(&raw);
        idat.extend(((b << 16) | a).to_be_bytes());
        let mut ihdr = Vec::new();
        ihdr.extend(image.width.to_be_bytes());
        ihdr.extend(image.height.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &idat);
        chunk(&mut out, b"IEND", &[]);
        out
    }
    struct Owned(std::path::PathBuf);impl Drop for Owned{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let root=Owned(std::env::temp_dir().join(format!("tc-parrot-sheet-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
    let dir=root.0.join("assets/minecraft/textures/entity/parrot");std::fs::create_dir_all(&dir).unwrap();
    for(i,name)in PARROT_SHEETS.iter().enumerate(){
        let color=[(20+i*40)as u8,100,180,255];let im=Image{width:32,height:32,rgba:color.repeat(32*32)};
        std::fs::write(dir.join(format!("{name}.png")),png_bytes(&im)).unwrap();
    }
    let sheets=load_local_parrot_sheets(&root.0).unwrap();
    for(i,im)in sheets.iter().enumerate(){assert_eq!((im.width,im.height),(64,64));assert_eq!(im.pixel(0,0),[(20+i*40)as u8,100,180,255]);}
    std::fs::remove_file(dir.join("parrot_grey.png")).unwrap();
    assert!(load_local_parrot_sheets(&root.0).is_err());
    let im=Image{width:32,height:16,rgba:vec![255;32*16*4]};
    std::fs::write(dir.join("parrot_grey.png"),png_bytes(&im)).unwrap();assert!(load_local_parrot_sheets(&root.0).is_err());
    println!("PARROT_LOCAL_SHEETS_OK synthetic5=1 exact_nearest=1 incomplete_refused=1 wrong_dimensions_refused=1");
}

// Local ocelot sheet only, never download or retain user assets.
// The atlas is square; nearest height expansion preserves normalized UV.
#[cfg(feature="qa-ocelot-visual")]
pub(crate) fn load_local_ocelot_sheet(path:&Path)->Result<Image,String>{
    let source=Source::open(path)?;
    let raw=source.read_exact_capped("assets/minecraft/textures/entity/cat/ocelot.png",256*1024)
        .ok_or("folha local da jaguatirica ausente")?;
    let img=decode_png_capped(&raw,128,64*1024)?;
    if !matches!((img.width,img.height),(64,32)|(128,64)){return Err("folha da jaguatirica deve ter grade 64x32".into());}
    let img=img.scaled_nearest(64,32);
    for (x0,y0,x1,y1) in [(5,5,10,9),(26,6,30,22),(42,2,44,12),(10,15,12,21)]{
        if !(y0..y1).any(|y|(x0..x1).any(|x|img.pixel(x,y)[3]>=128)){return Err("região visível da folha local vazia".into());}
    }
    Ok(img.scaled_nearest(64,64))
}
#[cfg(feature="qa-ocelot-visual")]
pub(crate) fn fallback_ocelot_sheet()->Image{
    let mut rgba=Vec::with_capacity(64*32*4);
    for y in 0..32u32{for x in 0..64u32{
        let seed=(x/4).wrapping_mul(73856093)^(y/4).wrapping_mul(19349663);
        let spot=(x.wrapping_add(seed&3)%4==1)&&(y.wrapping_add((seed>>4)&3)%4<=1);
        let eye=y>=6&&y<=7&&(x==6||x==9);let muzzle=y>=26&&x<8;
        let color=if eye{[75u8,136,56]}else if muzzle{[198,171,113]}else if spot{[80,55,36]}else{[199,153,66]};
        let jitter=((x*13^y*23)%11)as i16-5;
        rgba.extend(color.map(|v|(i16::from(v)+jitter).clamp(0,255)as u8));rgba.push(255);
    }}
    Image{width:64,height:32,rgba}.scaled_nearest(64,64)
}
#[cfg(all(test,feature="qa-ocelot-visual"))]
#[test]
fn ocelot_original_sheet_fallback_no_media(){
    let img=fallback_ocelot_sheet();assert_eq!((img.width,img.height,img.rgba.len()),(64,64,64*64*4));
    assert!(img.rgba.chunks_exact(4).all(|p|p[3]==255));
    assert!(img.rgba.chunks_exact(4).any(|p|p[0]<100));assert!(img.rgba.chunks_exact(4).any(|p|p[0]>180));
    assert_eq!(img.rgba,fallback_ocelot_sheet().rgba);
    println!("OCELOT_VISUAL_SHEET_OK original_fallback=1 deterministic=1 square_atlas=1 no_assets_embedded=1");
}

#[cfg(all(test,feature="qa-ocelot-visual"))]
#[test]
fn ocelot_local_sheet_synthetic_exact_path_and_rejections(){
    fn png_bytes(image: &Image) -> Vec<u8> {
        fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend(name);
            out.extend(data);
            out.extend(crc32(&out[start..]).to_be_bytes());
        }
        let mut raw = Vec::new();
        for y in 0..image.height {
            raw.push(0);
            let start = (y * image.width * 4) as usize;
            raw.extend_from_slice(&image.rgba[start..start + (image.width * 4) as usize]);
        }
        assert!(raw.len() <= u16::MAX as usize, "fixture cabe num bloco stored");
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &raw {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        let mut idat = vec![0x78, 0x01, 0x01];
        idat.extend((raw.len() as u16).to_le_bytes());
        idat.extend((!(raw.len() as u16)).to_le_bytes());
        idat.extend(&raw);
        idat.extend(((b << 16) | a).to_be_bytes());
        let mut ihdr = Vec::new();
        ihdr.extend(image.width.to_be_bytes());
        ihdr.extend(image.height.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &idat);
        chunk(&mut out, b"IEND", &[]);
        out
    }
    struct Owned(std::path::PathBuf);impl Drop for Owned{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let root=Owned(std::env::temp_dir().join(format!("tc-ocelot-sheet-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
    let dir=root.0.join("assets/minecraft/textures/entity/cat");std::fs::create_dir_all(&dir).unwrap();
    let path=dir.join("ocelot.png");
    assert!(load_local_ocelot_sheet(&root.0).is_err());
    let rgba=(0..32u32).flat_map(|y|(0..64u32).flat_map(move|x|[x as u8,y as u8,75,255])).collect();
    let img=Image{width:64,height:32,rgba};std::fs::write(&path,png_bytes(&img)).unwrap();
    let got=load_local_ocelot_sheet(&root.0).unwrap();assert_eq!(got.rgba,img.scaled_nearest(64,64).rgba);
    let bad=Image{width:32,height:32,rgba:vec![255;32*32*4]};std::fs::write(&path,png_bytes(&bad)).unwrap();assert!(load_local_ocelot_sheet(&root.0).is_err());
    let transparent=Image{width:64,height:32,rgba:vec![0;64*32*4]};std::fs::write(&path,png_bytes(&transparent)).unwrap();assert!(load_local_ocelot_sheet(&root.0).is_err());
    println!("OCELOT_LOCAL_SHEET_OK exact_path=1 nearest_bytes=1 wrong_dimensions_refused=1 alpha_refused=1 missing_refused=1 synthetic_only=1");
}

#[cfg(feature="qa-equine-cargo-app")]
fn equine_panels_from_sheet(sheet:&Image)->[Option<HudSpriteMesh>;2]{
    if sheet.width<256||sheet.width!=sheet.height||sheet.width%256!=0{return [None,None];}
    [false,true].map(|chested|{
        let mut panel=sheet.crop_frac([0.,0.,176./256.,166./256.]).scaled_nearest(176,166);
        if chested{
            let chest=sheet.crop_frac([0.,166./256.,90./256.,54./256.]).scaled_nearest(90,54);
            for y in 0..54usize{for x in 0..90usize{
                let src=(y*90+x)*4;let dst=((y+17)*176+x+79)*4;
                if chest.rgba[src+3]!=0{panel.rgba[dst..dst+4].copy_from_slice(&chest.rgba[src..src+4]);}
            }}
        }
        let mesh=HudSpriteMesh::bake(&panel);(!mesh.rects.is_empty()).then_some(mesh)
    })
}

#[cfg(feature="qa-equine-visual")]
pub(crate) const EQUINE_SHEETS:[&str;4]=["donkey","mule","horse_skeleton","horse_zombie"];
#[cfg(feature="qa-equine-visual")]
pub(crate) fn load_local_equine_sheets(path:&Path)->Result<[Image;4],String>{
    let source=Source::open(path)?;
    let mut rows=Vec::new();
    for name in EQUINE_SHEETS{
        let key=format!("assets/minecraft/textures/entity/horse/{name}.png");
        let raw=source.read_exact_capped(&key,512*1024).ok_or_else(||format!("folha local ausente: {name}"))?;
        let img=decode_png_capped(&raw,512,2*1024*1024).map_err(|e|format!("{name}: {e}"))?;
        if img.width<64||img.width!=img.height||img.width%64!=0||img.width>512||!img.rgba.chunks_exact(4).any(|p|p[3]>0){return Err(format!("folha equina inválida: {name}"));}
        rows.push(img.scaled_nearest(64,64));
    }
    rows.try_into().map_err(|_|"quatro folhas equinas".into())
}
#[cfg(feature="qa-equine-visual")]
pub(crate) fn fallback_equine_sheets()->[Image;4]{
    let palette=[[111i32,108,99],[101,66,40],[197,190,166],[92,119,58]];
    std::array::from_fn(|k|{
        let mut rgba=vec![0;64*64*4];
        for y in 0..64usize{for x in 0..64usize{
            let noise=((x*13+y*29+(x*y)%19+k*17)%19)as i32-9;
            let stripe=if x<12&&y<12{-20}else if y<15||y>52{8}else{0};
            let p=(y*64+x)*4;
            for c in 0..3{rgba[p+c]=(palette[k][c]+noise+stripe).clamp(0,255)as u8;}
            rgba[p+3]=255;
        }}
        Image{width:64,height:64,rgba}
    })
}
#[cfg(all(test,feature="qa-equine-visual"))]
#[test]
fn equine_local_sheets_synthetic_four_paths_and_fallback(){
    fn png_bytes(image: &Image) -> Vec<u8> {
        fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend(name);
            out.extend(data);
            out.extend(crc32(&out[start..]).to_be_bytes());
        }
        let mut raw = Vec::new();
        for y in 0..image.height {
            raw.push(0);
            let start = (y * image.width * 4) as usize;
            raw.extend_from_slice(&image.rgba[start..start + (image.width * 4) as usize]);
        }
        assert!(raw.len() <= u16::MAX as usize, "fixture cabe num bloco stored");
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &raw {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        let mut idat = vec![0x78, 0x01, 0x01];
        idat.extend((raw.len() as u16).to_le_bytes());
        idat.extend((!(raw.len() as u16)).to_le_bytes());
        idat.extend(&raw);
        idat.extend(((b << 16) | a).to_be_bytes());
        let mut ihdr = Vec::new();
        ihdr.extend(image.width.to_be_bytes());
        ihdr.extend(image.height.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &idat);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    struct Owned(std::path::PathBuf);impl Drop for Owned{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let root=Owned(std::env::temp_dir().join(format!("tc-equine-sheet-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
    let dir=root.0.join("assets/minecraft/textures/entity/horse");std::fs::create_dir_all(&dir).unwrap();
    let sheets=fallback_equine_sheets();
    for(i,n)in EQUINE_SHEETS.iter().enumerate(){std::fs::write(dir.join(format!("{n}.png")),png_bytes(&sheets[i])).unwrap();}
    let got=load_local_equine_sheets(&root.0).unwrap();for i in 0..4{assert_eq!(got[i].rgba,sheets[i].rgba);}
    assert_ne!(sheets[0].rgba,sheets[1].rgba);assert_ne!(sheets[2].rgba,sheets[3].rgba);
    let bad=Image{width:64,height:32,rgba:vec![255;64*32*4]};std::fs::write(dir.join("donkey.png"),png_bytes(&bad)).unwrap();assert!(load_local_equine_sheets(&root.0).is_err());
    std::fs::remove_file(dir.join("donkey.png")).unwrap();assert!(load_local_equine_sheets(&root.0).is_err());
    println!("EQUINE_LOCAL_SHEETS_OK four_exact_paths=1 exact_synthetic=1 original_fallback=1 wrong_geometry_refused=1 no_media_embedded=1");
}

// Iron helmet sheet is read only from the player's authorized local pack.
// The 64x32 model sheet is padded into a 64x64 atlas layer, not stretched.
#[cfg(feature="qa-skeleton-trap-visual")]
fn pad_skeleton_helmet(img:Image)->Result<Image,String>{
    if img.width<64||img.width>512||img.width%64!=0||img.height*2!=img.width||!img.rgba.chunks_exact(4).any(|p|p[3]>0){return Err("folha de capacete inválida".into())}
    let scaled=img.scaled_nearest(64,32);let mut rgba=vec![0;64*64*4];rgba[..64*32*4].copy_from_slice(&scaled.rgba);Ok(Image{width:64,height:64,rgba})
}
#[cfg(feature="qa-skeleton-trap-visual")]
pub(crate) fn load_local_skeleton_helmet(path:&Path)->Result<Image,String>{
    let source=Source::open(path)?;
    let raw=source.read_exact_capped("assets/minecraft/textures/models/armor/iron_layer_1.png",512*1024).ok_or("folha local de ferro ausente")?;
    pad_skeleton_helmet(decode_png_capped(&raw,512,2*1024*1024).map_err(|e|e.to_string())?)
}
#[cfg(feature="qa-skeleton-trap-visual")]
pub(crate) fn fallback_skeleton_helmet()->Image{
    let mut rgba=vec![0;64*64*4];
    for y in 0..16usize{for x in 0..32usize{
        let top=(8..16).contains(&x)&&y<8;
        let side=y>=8&&(x<8||x>=16);
        let face=(8..16).contains(&x)&&y>=8&&(y<11||x==8||x==15);
        if !(top||side||face){continue}
        let n=((x*19+y*11+x*y)%19)as i32-9;let tone=if y==8||y==15{185}else{207};
        let p=(y*64+x)*4;for c in 0..3{rgba[p+c]=(tone+n).clamp(0,255)as u8};rgba[p+3]=255;
    }}
    Image{width:64,height:64,rgba}
}
#[cfg(all(test,feature="qa-skeleton-trap-visual"))]
#[test]
fn skeleton_trap_visual_helmet_padding_exact_pixels(){
    let rgba=(0..64*32).flat_map(|i|[(i%251)as u8,21,31,255]).collect::<Vec<_>>();
    let out=pad_skeleton_helmet(Image{width:64,height:32,rgba:rgba.clone()}).unwrap();
    assert_eq!(&out.rgba[..64*32*4],&rgba);assert!(out.rgba[64*32*4..].iter().all(|&v|v==0));
    assert!(pad_skeleton_helmet(Image{width:64,height:64,rgba:vec![255;64*64*4]}).is_err());
    let fallback=fallback_skeleton_helmet();assert!(fallback.rgba.chunks_exact(4).any(|v|v[3]==255));
    assert!(fallback.rgba[64*32*4..].iter().all(|&v|v==0));assert_eq!(fallback.rgba[(13*64+12)*4+3],0);
    println!("SKELETON_TRAP_HELMET_SHEET_OK exact_padding=1 fallback_alpha=1 wrong_geometry_refused=1");
}

#[cfg(all(test,feature="qa-spawn-egg-catalog"))]
#[test]
fn spawn_egg_local_art_two_tints_all_native_views_no_atlas_change(){
    let tmp=std::env::temp_dir().join(format!("techcraft-spawn-egg-art-{}",std::process::id()));
    let p=tmp.join(texture_rel("item/spawn_egg"));std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    // Original synthetic two-pixel fixtures: opaque white base, transparent
    // left and opaque white right overlay. No external artwork.
    std::fs::write(p,[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,2,0,0,0,1,8,6,0,0,0,244,34,127,138,0,0,0,20,73,68,65,84,120,1,1,9,0,246,255,0,255,255,255,255,255,255,255,255,35,229,7,249,117,246,51,182,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    std::fs::write(tmp.join(texture_rel("item/spawn_egg_overlay")),[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,2,0,0,0,1,8,6,0,0,0,244,34,127,138,0,0,0,20,73,68,65,84,120,1,1,9,0,246,255,0,255,255,255,0,255,255,255,255,30,234,6,250,181,182,56,71,0,0,0,0,73,69,78,68,174,66,96,130u8]).unwrap();
    let pack=load_from_path(&tmp).unwrap();
    let original=tex::generate_atlas();let mut terrain=original.clone();apply_pack_to_atlas(&pack,&mut terrain);
    assert_eq!(terrain,original,"egg item sprites must preserve terrain atlas");
    #[cfg(feature="qa-general80-equine-combined")] {
        crate::viewmodel::equine_egg_old_held_prefix_qa(&terrain,None);
        crate::viewmodel::equine_egg_old_held_prefix_qa(&terrain,Some(&pack));
    }
    for egg in crate::spawn_egg::catalog(){
        let [r,g,b]=egg.color(0);let primary=[r,g,b,255];let[r,g,b]=egg.color(1);let secondary=[r,g,b,255];
        let image=pack.item_icon(egg.name).unwrap();assert_eq!(image.pixel(0,0),primary);assert_eq!(image.pixel(15,0),secondary);
        let inv=pack.inventory_model_sprite(egg.name).unwrap();assert!(inv.rects.iter().any(|r|r.color==primary));assert!(inv.rects.iter().any(|r|r.color==secondary));
        let creative=pack.creative_model_sprite(egg.name).unwrap();assert!(creative.rects.iter().any(|r|r.color==primary));assert!(creative.rects.iter().any(|r|r.color==secondary));
        assert!(pack.menu_icon_atlas_uv(egg.name).is_none());
        let drop=&pack.drop_icons.iter().find(|(i,_)|*i==egg.item).unwrap().1;assert_eq!(drop.pixel(0,0),primary);assert_eq!(drop.pixel(15,0),secondary);
    }
    std::fs::remove_dir_all(tmp).unwrap();
    println!("SPAWN_EGG_LOCAL_ART_OK selected_items={} source_tints=2 hud_inventory_creative_drop=1 existing_atlas_exact=1 synthetic=1",crate::spawn_egg::catalog().count());
}

// Local rabbit sheets, strict all-six acquisition, original fallback only.
// Nearest square expansion retains the model's normalized 64x32 UV.
#[cfg(feature="qa-spawn-egg-rabbit-visual")]
pub(crate) fn local_rabbit_egg_sheets(path:&Path)->Result<[Image;6],String>{
    use crate::spawn_egg_farm::RabbitVariant;let source=Source::open(path)?;let mut rows=Vec::with_capacity(6);
    for i in 0..6{let v=RabbitVariant::from_byte(i).unwrap();let name=v.local_key();let key=format!("assets/minecraft/textures/entity/rabbit/{name}.png");
        let raw=source.read_exact_capped(&key,256*1024).ok_or_else(||format!("folha local de coelho ausente: {name}"))?;
        let im=decode_png_capped(&raw,256,128*1024)?;if !matches!((im.width,im.height),(64,32)|(128,64)|(256,128)){return Err(format!("folha de coelho inválida: {name}"))}
        let im=im.scaled_nearest(64,32);if im.rgba.chunks_exact(4).filter(|p|p[3]>=128).count()<128{return Err(format!("folha de coelho vazia: {name}"))}
        rows.push(im.scaled_nearest(64,64));
    } rows.try_into().map_err(|_|"seis folhas obrigatórias".into())
}
#[cfg(feature="qa-spawn-egg-rabbit-visual")]
pub(crate) fn fallback_rabbit_egg_sheets()->[Image;6]{
    let colors:[[u8;3];6]=[[136,91,55],[225,224,211],[38,35,39],[227,223,211],[192,146,67],[138,128,116]];
    std::array::from_fn(|i|{
        let mut rgba=Vec::with_capacity(64*32*4);
        for y in 0..32u32{for x in 0..64u32{
            let mut base=colors[i];if i==3&&((x/5+y/4)%5==1){base=[67,58,54];}
            if i==5&&((x+y*3)%7<3){base=[100,96,91];}
            let n=((x*11^y*29^((i as u32)*17))%13)as i16-6;
            rgba.extend(base.map(|v|(i16::from(v)+n).clamp(0,255)as u8));rgba.push(255);
        }}
        Image{width:64,height:32,rgba}.scaled_nearest(64,64)
    })
}
#[cfg(all(test,feature="qa-spawn-egg-rabbit-visual"))]
#[test]fn spawn_egg_rabbit_local_six_source_sheets_and_fallback(){
    fn png_bytes(image: &Image) -> Vec<u8> {
        fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend(name);
            out.extend(data);
            out.extend(crc32(&out[start..]).to_be_bytes());
        }
        let mut raw = Vec::new();
        for y in 0..image.height {
            raw.push(0);
            let start = (y * image.width * 4) as usize;
            raw.extend_from_slice(&image.rgba[start..start + (image.width * 4) as usize]);
        }
        assert!(raw.len() <= u16::MAX as usize, "fixture cabe num bloco stored");
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &raw {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        let mut idat = vec![0x78, 0x01, 0x01];
        idat.extend((raw.len() as u16).to_le_bytes());
        idat.extend((!(raw.len() as u16)).to_le_bytes());
        idat.extend(&raw);
        idat.extend(((b << 16) | a).to_be_bytes());
        let mut ihdr = Vec::new();
        ihdr.extend(image.width.to_be_bytes());
        ihdr.extend(image.height.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &idat);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    use crate::spawn_egg_farm::RabbitVariant;
    struct Owned(std::path::PathBuf);impl Drop for Owned{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let root=Owned(std::env::temp_dir().join(format!("tc-rabbit-egg-sheets-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
    let dir=root.0.join("assets/minecraft/textures/entity/rabbit");std::fs::create_dir_all(&dir).unwrap();
    for i in 0..6{let name=RabbitVariant::from_byte(i).unwrap().local_key();let mut im=Image{width:64,height:32,rgba:[20+i*30,100,170,255].repeat(64*32)};im.rgba[4*64..4*65].copy_from_slice(&[13,17,19,255]);std::fs::write(dir.join(format!("{name}.png")),png_bytes(&im)).unwrap();}
    let sheets=local_rabbit_egg_sheets(&root.0).unwrap();for (i,im) in sheets.iter().enumerate(){assert_eq!((im.width,im.height),(64,64));assert_eq!(im.pixel(0,0),[20+i as u8*30,100,170,255]);assert_eq!(im.pixel(0,2),[13,17,19,255]);assert_eq!(im.pixel(0,3),[13,17,19,255]);}
    std::fs::remove_file(dir.join("salt.png")).unwrap();assert!(local_rabbit_egg_sheets(&root.0).is_err());
    let bad=Image{width:64,height:64,rgba:vec![255;64*64*4]};std::fs::write(dir.join("salt.png"),png_bytes(&bad)).unwrap();assert!(local_rabbit_egg_sheets(&root.0).is_err());
    let fallback=fallback_rabbit_egg_sheets();for(a,x)in fallback.iter().enumerate(){assert_eq!(x.rgba.len(),64*64*4);for y in &fallback[a+1..]{assert_ne!(x.rgba,y.rgba);}}
    println!("SPAWN_EGG_RABBIT_SHEETS_OK six_local=1 exact_uv_expand=1 all_or_none=1 wrong_shape_refused=1 six_original_fallback=1");
}

#[cfg(all(test,feature="qa-mycelium-native"))]
#[test]
fn mycelium_local_texture_pack_actual_world_and_item_routes(){
    fn png_bytes(image: &Image) -> Vec<u8> {
        fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend(name);
            out.extend(data);
            out.extend(crc32(&out[start..]).to_be_bytes());
        }
        let mut raw = Vec::new();
        for y in 0..image.height {
            raw.push(0);
            let start = (y * image.width * 4) as usize;
            raw.extend_from_slice(&image.rgba[start..start + (image.width * 4) as usize]);
        }
        assert!(raw.len() <= u16::MAX as usize, "fixture cabe num bloco stored");
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &raw {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        let mut idat = vec![0x78, 0x01, 0x01];
        idat.extend((raw.len() as u16).to_le_bytes());
        idat.extend((!(raw.len() as u16)).to_le_bytes());
        idat.extend(&raw);
        idat.extend(((b << 16) | a).to_be_bytes());
        let mut ihdr = Vec::new();
        ihdr.extend(image.width.to_be_bytes());
        ihdr.extend(image.height.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &idat);
        chunk(&mut out, b"IEND", &[]);
        out
    }
    use crate::{mycelium_native as m,block::BlockRegistry,item::ItemRegistry};
    struct Owned(std::path::PathBuf);impl Drop for Owned{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let root=Owned(std::env::temp_dir().join(format!("tc-myc-textures-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
    std::fs::create_dir(&root.0).unwrap();
    let mut expected=HashMap::new();
    for (i,(tile,key)) in m::TILES.into_iter().enumerate(){
        // Original authored test pixels, distinctive faces and one
        // individual pixel; no game or third-party texture bytes.
        let mut im=Image{width:16,height:16,rgba:[40+i as u8*60,80+i as u8*20,150-i as u8*30,255].repeat(256)};
        im.rgba[4*19..4*20].copy_from_slice(&[200,20+i as u8*40,70,255]);
        let path=root.0.join(texture_rel(key));std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(&path,png_bytes(&im)).unwrap();
        expected.insert(tile,im.scaled_nearest(tex::TILE_SIZE,tex::TILE_SIZE));
    }
    let pack=load_from_path(&root.0).unwrap();let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let stride=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    for (tile,img) in &expected{
        let start=usize::from(*tile)*stride;
        assert_eq!(pack.tiles[tile].rgba,img.rgba);assert_eq!(&atlas[start..start+stride],img.rgba.as_slice());
    }
    let side=&expected[&m::SIDE];let top=&expected[&m::TOP];
    assert_eq!(pack.item_icon(m::NAME).unwrap().rgba,iso_block_icon(side,top,1.).rgba);
    assert_eq!(pack.inventory_icon(m::NAME).unwrap().rgba,java_inventory_cube(side,top).rgba);
    assert!(pack.inventory_model_sprite(m::NAME).is_some());assert!(pack.creative_model_sprite(m::NAME).is_some());assert!(pack.menu_icon_atlas_uv(m::NAME).is_none());
    let blocks=BlockRegistry::new();let reg=ItemRegistry::new();let item=reg.get(m::ITEM).unwrap();
    assert_eq!(item.places,Some(m::DRY));assert!(matches!(crate::viewmodel::categoria(item),crate::viewmodel::Categoria::Bloco));
    assert_eq!(blocks.get(m::DRY).face_tile(1),m::TOP);assert_eq!(blocks.get(m::DRY).face_tile(0),m::SIDE);assert_eq!(blocks.get(m::SNOWY).face_tile(0),m::SNOW_SIDE);
    assert!(pack.drop_icons.iter().all(|(id,_)|*id!=m::ITEM));
    let held=crate::viewmodel::SpriteAtlas::com_pacote(&atlas,Some(&pack));assert!(!held.itens.contains_key(&m::ITEM));assert!(!held.drop_layers.contains_key(&m::ITEM));
    println!("MYCELIUM_LOCAL_TEXTURES_OK actual_tiles=3 exact_rgba=1 hotbar_local=1 personal_local=1 creative_local=1 native_block_held_drop=1 no_repack=1");
}

#[cfg(test)]
#[test]
fn feedback_drop_exact_actual_local_pack_preserves_every_drop_pixel(){
    // Authored synthetic one-pixel PNG fixtures, never source artwork.
    let top=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,8,168,208,248,15,0,3,252,1,240,228,95,232,199,0,0,0,0,73,69,78,68,174,66,96,130u8];
    let side=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,208,8,168,248,15,0,3,132,1,240,105,106,22,91,0,0,0,0,73,69,78,68,174,66,96,130u8];
    let tmp=std::env::temp_dir().join(format!("tc-feedback-drop-pack-{}",std::process::id()));
    assert!(!tmp.exists());std::fs::create_dir(&tmp).unwrap();
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(tmp.clone());
    for (i,&(_,asset)) in DROP_ITEM_ASSETS.iter().enumerate(){
        let path=tmp.join(texture_rel(asset));std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(path,if i%2==0{top}else{side}).unwrap();
    }
    let pack=load_from_path(&tmp).unwrap();
    assert!(pack.drop_icons.len()>20);let mut atlas=tex::generate_atlas();apply_pack_to_atlas(&pack,&mut atlas);
    let sprites=crate::viewmodel::SpriteAtlas::com_pacote(&atlas,Some(&pack));let stride=64*64*4;
    let distinct:std::collections::HashSet<_>=sprites.drop_layers.values().collect();
    let count=pack.drop_icons.len();let appended=sprites.total_camadas()-sprites.uv_debug_camada-1;
    assert!((appended as usize)<count);assert!(distinct.len()<=count);
    // Actual lookup used by world drops: compare every retained final item
    // with original exact nearest64 bytes, including the shared held pages.
    let mut expected=std::collections::HashMap::new();
    for (id,img) in &pack.drop_icons{expected.insert(*id,img.scaled_nearest(64,64).rgba);}
    assert_eq!(sprites.drop_layers.len(),expected.len());
    for (id,pixels) in expected{
        let layer=u32::from(sprites.drop_layers[&id]);
        let start=(layer-sprites.primeira_camada)as usize*stride;
        assert_eq!(&sprites.camadas[start..start+stride],pixels.as_slice(),"item {id:?}");
    }
    println!("FEEDBACK_DROP_EXACT_REAL_PACK_OK local_fixture_items={count} appended={appended} all_rgba_exact=1 no_foreign_art=1");
}


#[cfg(all(test,feature="visual-approved-native-rigs"))]
#[test]
fn panda_partial_mapping_fail_closed(){
    let root=std::env::temp_dir().join(format!("tc-panda-partial-authority-{}",std::process::id()));
    std::fs::create_dir(&root).unwrap();
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Clean(root.clone());
    let source=Source::Folder(vec![root]);
    let mut tiles=HashMap::new();
    assert_eq!(panda_pack_authority(&source,&tiles),[Some(false);2]);
    let pixel=Image{width:1,height:1,rgba:vec![8,9,10,255]};
    tiles.insert(tex::TILE_PANDA_CORPO,pixel.clone());
    assert_eq!(panda_pack_authority(&source,&tiles),[Some(true),Some(false)]);
    tiles.remove(&tex::TILE_PANDA_CORPO);tiles.insert(tex::TILE_PANDA_ROSTO,pixel);
    assert_eq!(panda_pack_authority(&source,&tiles),[Some(true),Some(false)]);
    println!("COMPOSITE_PANDA_PARTIAL_TILE_OK body_only=1 face_only=1 no_override=1");
}
