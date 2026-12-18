//! Optional ECP4 trailer. Strings are identifiers, not image data.
use super::super::{BannerKey, MAX_PLAN_BANNERS, WORLD_HEIGHT};
use super::{CityPlanError, Reader, Result};
use crate::end_city::{BannerDescriptor, BannerOrientation::*};
use crate::vanilla_structure::{
    token, valid_pattern_id, BannerLayer, BannerLayers, MAX_BANNER_LAYERS,
};
use std::collections::BTreeMap;

const MAX_COORD: i32 = 30_000_000;

fn position((x, y, z): BannerKey) -> Result<()> {
    if (-MAX_COORD..=MAX_COORD).contains(&x)
        && (-MAX_COORD..=MAX_COORD).contains(&z)
        && (0..WORLD_HEIGHT).contains(&y)
    {
        Ok(())
    } else {
        Err(CityPlanError::InvalidRecord)
    }
}

fn write_string(out: &mut Vec<u8>, s: &str, limit: usize) -> Result<()> {
    if s.is_empty() || s.len() > limit {
        return Err(CityPlanError::InvalidRecord);
    }
    out.push(s.len() as u8);
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

fn read_string(r: &mut Reader<'_>, limit: usize) -> Result<String> {
    let n = usize::from(r.take::<1>()?[0]);
    if n == 0 || n > limit {
        return Err(CityPlanError::InvalidRecord);
    }
    let (front, rest) = r.0.split_at_checked(n).ok_or(CityPlanError::Size)?;
    r.0 = rest;
    Ok(std::str::from_utf8(front)
        .map_err(|_| CityPlanError::InvalidRecord)?
        .to_owned())
}

fn valid_layer(layer: &BannerLayer) -> Result<()> {
    let valid = match layer {
        BannerLayer::Modern { pattern, color } => valid_pattern_id(pattern) && token(color, 32),
        BannerLayer::Legacy {
            pattern_code,
            color_id,
        } => token(pattern_code, 16) && *color_id < 16,
    };
    if valid {
        Ok(())
    } else {
        Err(CityPlanError::InvalidRecord)
    }
}

pub(super) fn encode(banners: &BTreeMap<BannerKey, BannerDescriptor>) -> Result<Vec<u8>> {
    if banners.is_empty() {
        return Ok(Vec::new());
    }
    if banners.len() > MAX_PLAN_BANNERS {
        return Err(CityPlanError::Size);
    }
    let mut out = Vec::new();
    out.extend((banners.len() as u16).to_le_bytes());
    for (&(x, y, z), banner) in banners {
        position((x, y, z))?;
        if !banner.valid_base() {
            return Err(CityPlanError::InvalidRecord);
        }
        out.extend(x.to_le_bytes());
        out.extend((y as u16).to_le_bytes());
        out.extend(z.to_le_bytes());
        out.push(match banner.orientation {
            Standing(rotation) => rotation,
            North => 16,
            East => 17,
            South => 18,
            West => 19,
        });
        write_string(&mut out, &banner.block, 64)?;
        match &banner.layers {
            BannerLayers::Missing => out.push(0),
            BannerLayers::Unsupported => out.push(1),
            BannerLayers::Layers(layers) => {
                if layers.len() > MAX_BANNER_LAYERS {
                    return Err(CityPlanError::InvalidRecord);
                }
                out.extend([2, layers.len() as u8]);
                for layer in layers.iter() {
                    valid_layer(layer)?;
                    match layer {
                        BannerLayer::Modern { pattern, color } => {
                            out.push(0);
                            write_string(&mut out, pattern, 128)?;
                            write_string(&mut out, color, 32)?;
                        }
                        BannerLayer::Legacy {
                            pattern_code,
                            color_id,
                        } => {
                            out.push(1);
                            write_string(&mut out, pattern_code, 16)?;
                            out.push(*color_id);
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}

pub(super) fn decode(r: &mut Reader<'_>, allow_empty: bool) -> Result<BTreeMap<BannerKey, BannerDescriptor>> {
    let count = usize::from(u16::from_le_bytes(r.take()?));
    if count > MAX_PLAN_BANNERS || (count == 0 && !allow_empty) {
        return Err(CityPlanError::Size);
    }
    let mut out = BTreeMap::new();
    let mut last = None;
    for _ in 0..count {
        let key = (
            i32::from_le_bytes(r.take()?),
            i32::from(u16::from_le_bytes(r.take()?)),
            i32::from_le_bytes(r.take()?),
        );
        position(key)?;
        if last.is_some_and(|p| p >= key) {
            return Err(CityPlanError::InvalidRecord);
        }
        last = Some(key);
        let orientation = match r.take::<1>()?[0] {
            n @ 0..=15 => Standing(n),
            16 => North,
            17 => East,
            18 => South,
            19 => West,
            _ => return Err(CityPlanError::InvalidRecord),
        };
        let block = read_string(r, 64)?;
        let layers = match r.take::<1>()?[0] {
            0 => BannerLayers::Missing,
            1 => BannerLayers::Unsupported,
            2 => {
                let n = usize::from(r.take::<1>()?[0]);
                if n > MAX_BANNER_LAYERS {
                    return Err(CityPlanError::InvalidRecord);
                }
                let mut layers = Vec::with_capacity(n);
                for _ in 0..n {
                    let layer = match r.take::<1>()?[0] {
                        0 => BannerLayer::Modern {
                            pattern: read_string(r, 128)?,
                            color: read_string(r, 32)?,
                        },
                        1 => BannerLayer::Legacy {
                            pattern_code: read_string(r, 16)?,
                            color_id: r.take::<1>()?[0],
                        },
                        _ => return Err(CityPlanError::InvalidRecord),
                    };
                    valid_layer(&layer)?;
                    layers.push(layer);
                }
                BannerLayers::Layers(layers.into_boxed_slice())
            }
            _ => return Err(CityPlanError::InvalidRecord),
        };
        let banner = BannerDescriptor {
            block,
            orientation,
            layers,
        };
        if !banner.valid_base() {
            return Err(CityPlanError::InvalidRecord);
        }
        out.insert(key, banner);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptor(layers: BannerLayers) -> BannerDescriptor {
        BannerDescriptor {
            block: "minecraft:magenta_wall_banner".into(),
            orientation: East,
            layers,
        }
    }

    #[test]
    fn formatos_e_estados_distintos_sobrevivem_sem_png() {
        let layers = BannerLayers::Layers(
            vec![
                BannerLayer::Modern {
                    pattern: "minecraft:stripe_top".into(),
                    color: "black".into(),
                },
                BannerLayer::Legacy {
                    pattern_code: "bs".into(),
                    color_id: 8,
                },
            ]
            .into_boxed_slice(),
        );
        let all = BTreeMap::from([
            ((-1, 200, -1), descriptor(layers)),
            ((0, 200, -1), descriptor(BannerLayers::Layers(Box::new([])))),
            ((1, 200, -1), descriptor(BannerLayers::Missing)),
            ((2, 200, -1), descriptor(BannerLayers::Unsupported)),
        ]);
        let bytes = encode(&all).unwrap();
        let mut reader = Reader(&bytes);
        assert_eq!(decode(&mut reader, false).unwrap(), all);
        assert!(reader.0.is_empty());
        assert!(!bytes.windows(4).any(|w| w == b"IHDR"));
        for i in 0..bytes.len() {
            assert!(decode(&mut Reader(&bytes[..i]), false).is_err(), "prefixo {i}");
        }
    }

    #[test]
    fn limites_duplicatas_e_geometria_impossivel_sao_rejeitados() {
        let original = BTreeMap::from([((0, 200, 0), descriptor(BannerLayers::Missing))]);
        let bytes = encode(&original).unwrap();
        let mut bad = bytes.clone();
        bad[12] = 32; // orientação fora do conjunto
        assert_eq!(decode(&mut Reader(&bad), false), Err(CityPlanError::InvalidRecord));
        let mut repeated = bytes.clone();
        repeated[0] = 2;
        repeated.extend_from_slice(&bytes[2..]);
        assert_eq!(
            decode(&mut Reader(&repeated), false),
            Err(CityPlanError::InvalidRecord)
        );
        assert_eq!(decode(&mut Reader(&[1, 1]), false), Err(CityPlanError::Size));
        let mut wrong = descriptor(BannerLayers::Missing);
        wrong.orientation = Standing(1);
        assert_eq!(
            encode(&BTreeMap::from([((0, 200, 0), wrong)])),
            Err(CityPlanError::InvalidRecord)
        );
    }
}
