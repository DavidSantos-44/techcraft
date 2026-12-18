//! Composição no carregamento, sem atlas ou arquivos de terceiros no binário.
//! Desenhos que não puderem ser resolvidos não viram estandartes lisos.
use std::{collections::HashMap, path::Path, sync::Arc};

use super::{decode_png_capped, Image, Source};
use crate::vanilla_structure::{valid_pattern_id, BannerLayer, BannerLayers, MAX_BANNER_LAYERS};

const BASE: &str = "assets/minecraft/textures/entity/banner_base.png";
const BASE_MASK: &str = "assets/minecraft/textures/entity/banner/base.png";
const MAX_SIDE: u32 = 128;
const MAX_PNG_BYTES: usize = 512 * 1024;
const MAX_SCAN_BYTES: usize = 160 * 1024;
const MAX_ASSETS: usize = 64;
const MAX_DESIGNS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unresolved {
    MissingDescriptor,
    UnsupportedDescriptor,
    UnknownDye,
    MissingAsset,
    InvalidImage,
    IncompatibleSize,
    Budget,
}

type Sheet = Result<Arc<Image>, Unresolved>;

/// O chamador guarda o sprite no atlas em memória, não no save.
pub fn bake_from_local(path: &Path, input: &[(&str, &BannerLayers)]) -> Result<Vec<Sheet>, String> {
    let source = Source::open(path)?;
    Ok(bake(input, |path| {
        let bytes = source
            .read_exact_capped(path, MAX_PNG_BYTES)
            .ok_or(Unresolved::MissingAsset)?;
        decode_sheet(&bytes)
    }))
}

fn decode_sheet(bytes: &[u8]) -> Result<Image, Unresolved> {
    // Limite aplicado tanto no IHDR quanto na descompressão.
    let img =
        decode_png_capped(bytes, MAX_SIDE, MAX_SCAN_BYTES).map_err(|_| Unresolved::InvalidImage)?;
    checked(img)
}

fn checked(img: Image) -> Result<Image, Unresolved> {
    if !(1..=MAX_SIDE).contains(&img.width)
        || !(1..=MAX_SIDE).contains(&img.height)
        || img.rgba.len() != (img.width * img.height * 4) as usize
    {
        return Err(Unresolved::InvalidImage);
    }
    Ok(img)
}

fn dye(name: &str) -> Result<[u8; 3], Unresolved> {
    let rgb: u32 = match name {
        "white" => 0xf9fffe,
        "orange" => 0xf9801d,
        "magenta" => 0xc74ebd,
        "light_blue" => 0x3ab3da,
        "yellow" => 0xfed83d,
        "lime" => 0x80c71f,
        "pink" => 0xf38baa,
        "gray" => 0x474f52,
        "light_gray" => 0x9d9d97,
        "cyan" => 0x169c9c,
        "purple" => 0x8932b8,
        "blue" => 0x3c44aa,
        "brown" => 0x835432,
        "green" => 0x5e7c16,
        "red" => 0xb02e26,
        "black" => 0x1d1d21,
        _ => return Err(Unresolved::UnknownDye),
    };
    let [_, r, g, b] = rgb.to_be_bytes();
    Ok([r, g, b])
}

type Design = Vec<(String, [u8; 3])>;

fn design(block: &str, layers: &BannerLayers) -> Result<Design, Unresolved> {
    let BannerLayers::Layers(layers) = layers else {
        return Err(match layers {
            BannerLayers::Missing => Unresolved::MissingDescriptor,
            _ => Unresolved::UnsupportedDescriptor,
        });
    };
    if layers.len() > MAX_BANNER_LAYERS {
        return Err(Unresolved::UnsupportedDescriptor);
    }
    let color = block
        .strip_prefix("minecraft:")
        .and_then(|s| {
            s.strip_suffix("_wall_banner")
                .or_else(|| s.strip_suffix("_banner"))
        })
        .ok_or(Unresolved::UnsupportedDescriptor)?;
    let mut out = vec![(BASE_MASK.into(), dye(color)?)];
    for layer in layers {
        let BannerLayer::Modern { pattern, color } = layer else {
            return Err(Unresolved::UnsupportedDescriptor);
        };
        if !valid_pattern_id(pattern) {
            return Err(Unresolved::UnsupportedDescriptor);
        }
        let (namespace, pattern) = pattern.split_once(':').unwrap_or(("minecraft", pattern));
        // Fora da relação vanilla id → máscara, precisaríamos resolver o asset_id
        // do registro, não adivinhar o nome do PNG de um datapack.
        if namespace != "minecraft" {
            return Err(Unresolved::UnsupportedDescriptor);
        }
        out.push((
            format!("assets/minecraft/textures/entity/banner/{pattern}.png"),
            dye(color)?,
        ));
    }
    Ok(out)
}

fn bake(
    input: &[(&str, &BannerLayers)],
    mut load: impl FnMut(&str) -> Result<Image, Unresolved>,
) -> Vec<Sheet> {
    let mut images = HashMap::<String, Sheet>::new();
    let mut sheets = HashMap::<Design, Sheet>::new();
    let mut image = |path: &str| {
        if let Some(cached) = images.get(path) {
            return cached.clone();
        }
        if images.len() == MAX_ASSETS {
            return Err(Unresolved::Budget);
        }
        let result = load(path).and_then(checked).map(Arc::new);
        images.insert(path.to_owned(), result.clone());
        result
    };
    input
        .iter()
        .map(|(block, layers)| {
            let design = design(block, layers)?;
            if let Some(cached) = sheets.get(&design) {
                return cached.clone();
            }
            if sheets.len() == MAX_DESIGNS {
                return Err(Unresolved::Budget);
            }
            let result = (|| {
                let mut dst = (*image(BASE)?).clone();
                for (path, color) in &design {
                    overlay(&mut dst, image(path)?.as_ref(), *color)?;
                }
                Ok(Arc::new(dst))
            })();
            sheets.insert(design, result.clone());
            result
        })
        .collect()
}

fn overlay(dst: &mut Image, src: &Image, dye: [u8; 3]) -> Result<(), Unresolved> {
    if (dst.width, dst.height) != (src.width, src.height) {
        return Err(Unresolved::IncompatibleSize);
    }
    for (dst, src) in dst.rgba.chunks_exact_mut(4).zip(src.rgba.chunks_exact(4)) {
        let a = u32::from(src[3]);
        if a == 0 {
            continue;
        }
        // Alpha-over em RGBA não pré-multiplicado; a cor da base
        // transparente não pode vazar para o pixel composto.
        let back = u32::from(dst[3]) * (255 - a);
        let front = 255 * a;
        let alpha = front + back;
        for c in 0..3 {
            let tinted = (u32::from(src[c]) * u32::from(dye[c]) + 127) / 255;
            dst[c] = ((tinted * front + u32::from(dst[c]) * back + alpha / 2) / alpha) as u8;
        }
        dst[3] = ((alpha + 127) / 255) as u8;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn layers(list: &[(&str, &str)]) -> BannerLayers {
        BannerLayers::Layers(
            list.iter()
                .map(|(pattern, color)| BannerLayer::Modern {
                    pattern: (*pattern).into(),
                    color: (*color).into(),
                })
                .collect(),
        )
    }
    fn px(color: [u8; 4]) -> Image {
        Image {
            width: 1,
            height: 1,
            rgba: color.to_vec(),
        }
    }

    #[test]
    fn caminho_publico_le_png_local_e_rejeita_dimensao_excessiva() {
        let root =
            std::env::temp_dir().join(format!("techcraft-banner-png-{}", std::process::id()));
        let base = root.join(BASE);
        let mask = root.join(BASE_MASK);
        std::fs::create_dir_all(mask.parent().unwrap()).unwrap();
        // PNG sintético: RGBA (21, 88, 117, 255).
        let mut png = [
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 16, 141,
            40, 253, 15, 0, 3, 74, 1, 226, 84, 156, 61, 133, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66,
            96, 130,
        ];
        std::fs::write(base, png).unwrap();
        std::fs::write(&mask, png).unwrap();
        let blank = layers(&[]);
        let input = [("minecraft:white_banner", &blank)];
        let good = bake_from_local(&root, &input).unwrap();
        assert_eq!(good[0].as_ref().unwrap().pixel(0, 0), [21, 88, 117, 255]);
        png[16..20].copy_from_slice(&(MAX_SIDE + 1).to_be_bytes());
        std::fs::write(&mask, png).unwrap();
        assert_eq!(
            bake_from_local(&root, &input).unwrap(),
            vec![Err(Unresolved::InvalidImage)]
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ordem_e_cache_compartilham_pixels_sem_misturar_estampas() {
        let a = layers(&[("stripe_top", "white"), ("minecraft:stripe_top", "red")]);
        let b = layers(&[("stripe_top", "red"), ("stripe_top", "white")]);
        let count = Cell::new(0);
        let output = bake(
            &[
                ("minecraft:blue_banner", &a),
                ("minecraft:blue_wall_banner", &a),
                ("minecraft:blue_banner", &b),
            ],
            |name| {
                count.set(count.get() + 1);
                if name == BASE {
                    Ok(px([83, 17, 98, 0]))
                } else if name == BASE_MASK {
                    Ok(px([255, 255, 255, 0]))
                } else {
                    assert!(name.ends_with("/stripe_top.png"));
                    Ok(px([255, 255, 255, 128]))
                }
            },
        );
        let ab = output[0].as_ref().unwrap();
        let ba = output[2].as_ref().unwrap();
        assert_eq!(count.get(), 3);
        assert!(Arc::ptr_eq(ab, output[1].as_ref().unwrap()));
        assert_eq!(ab.pixel(0, 0), [200, 115, 110, 192]);
        assert_eq!(ba.pixel(0, 0), [225, 186, 182, 192]);
    }

    #[test]
    fn descritor_incompleto_nao_abre_textura_ou_vira_pano_liso() {
        let unknown = layers(&[("cross", "burgundy")]);
        let escape = layers(&[("minecraft:../mask", "white")]);
        let custom = layers(&[("other:stripe", "white")]);
        let legacy = BannerLayers::Layers(Box::new([BannerLayer::Legacy {
            pattern_code: "ts".into(),
            color_id: 1,
        }]));
        let output = bake(
            &[
                ("minecraft:blue_banner", &BannerLayers::Missing),
                ("minecraft:blue_wall_banner", &BannerLayers::Unsupported),
                ("minecraft:blue_banner", &unknown),
                ("minecraft:blue_banner", &escape),
                ("minecraft:blue_banner", &custom),
                ("minecraft:blue_banner", &legacy),
            ],
            |_| panic!("descritor inválido abriu arquivo"),
        );
        assert_eq!(
            output,
            vec![
                Err(Unresolved::MissingDescriptor),
                Err(Unresolved::UnsupportedDescriptor),
                Err(Unresolved::UnknownDye),
                Err(Unresolved::UnsupportedDescriptor),
                Err(Unresolved::UnsupportedDescriptor),
                Err(Unresolved::UnsupportedDescriptor),
            ]
        );
    }

    #[test]
    fn incompleto_nao_publica_sprite_parcial_e_falha_tambem_e_cacheada() {
        let missing = layers(&[("cross", "blue")]);
        let blank = layers(&[]);
        let mut missing_reads = 0;
        let output = bake(
            &[
                ("minecraft:red_banner", &missing),
                ("minecraft:red_wall_banner", &missing),
                ("minecraft:red_banner", &blank),
            ],
            |path| match path {
                BASE => Ok(px([39, 59, 90, 255])),
                BASE_MASK => Ok(px([255; 4])),
                _ => {
                    missing_reads += 1;
                    Err(Unresolved::MissingAsset)
                }
            },
        );
        assert_eq!(missing_reads, 1);
        assert_eq!(output[0], Err(Unresolved::MissingAsset));
        assert_eq!(output[1], Err(Unresolved::MissingAsset));
        assert_eq!(output[2].as_ref().unwrap().pixel(0, 0), [176, 46, 38, 255]);
        let mismatch = bake(&[("minecraft:white_banner", &blank)], |path| {
            Ok(if path == BASE {
                px([1; 4])
            } else {
                Image {
                    width: 2,
                    height: 1,
                    rgba: vec![255; 8],
                }
            })
        });
        assert_eq!(mismatch, vec![Err(Unresolved::IncompatibleSize)]);
    }

    #[test]
    fn limite_de_folhas_preserva_cache_de_desenhos_repetidos() {
        let patterns: Vec<_> = (0..MAX_ASSETS)
            .map(|i| layers(&[(&format!("m{i}"), "white")]))
            .collect();
        let mut input: Vec<_> = patterns
            .iter()
            .map(|p| ("minecraft:white_banner", p))
            .collect();
        input.push(("minecraft:white_wall_banner", &patterns[0]));
        let mut reads = 0;
        let output = bake(&input, |_| {
            reads += 1;
            Ok(px([255; 4]))
        });
        assert_eq!(reads, MAX_ASSETS);
        assert_eq!(output[MAX_ASSETS - 2], Err(Unresolved::Budget));
        assert!(Arc::ptr_eq(
            output[0].as_ref().unwrap(),
            output.last().unwrap().as_ref().unwrap()
        ));
    }
}
