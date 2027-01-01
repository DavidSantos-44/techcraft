use crate::surfaces::MAX_RECORDS;
use crate::{Cell, ChunkKey, Environment, Session, Smoothed, Surface, CELLS};
use std::fmt::{Display, Formatter};
const MAGIC: &[u8; 4] = b"TCAM";
const VERSION: u16 = 1;
const HEADER: usize = 27;
const RECORD: usize = 8 + 8 + CELLS * 8;

#[derive(Debug, Eq, PartialEq)]
pub enum SaveError {
    Format,
    Version,
    Corruption,
    Invalid,
}
impl Display for SaveError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Format => "formato de clima inválido",
            Self::Version => "versão de clima incompatível",
            Self::Corruption => "integridade do estado de clima inválida",
            Self::Invalid => "estado de clima incoerente",
        })
    }
}
impl std::error::Error for SaveError {}
fn digest(a: &[u8]) -> u64 {
    a.iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}
fn get<const N: usize>(data: &mut &[u8]) -> Result<[u8; N], SaveError> {
    let (v, tail) = data.split_at_checked(N).ok_or(SaveError::Format)?;
    *data = tail;
    Ok(v.try_into().expect("tamanho conhecido"))
}
fn float(s: &mut &[u8]) -> Result<f32, SaveError> {
    Ok(f32::from_le_bytes(get(s)?))
}
impl Session {
    /// LE v1, floats IEEE preservados; digest FNV-1a para corrupção acidental.
    /// O integrador é responsável por gravação atômica e versão do mundo.
    pub fn save(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(HEADER + 68 + self.surfaces.len() * RECORD + 8);
        b.extend(MAGIC);
        b.extend(VERSION.to_le_bytes());
        b.extend(self.seed.to_le_bytes());
        b.extend(self.ms.to_le_bytes());
        b.extend((self.surfaces.len() as u32).to_le_bytes());
        if let Some((ms, v)) = self.listener.current() {
            b.push(1);
            b.extend(ms.to_le_bytes());
            for f in v.floats() {
                b.extend(f.to_le_bytes());
            }
        } else {
            b.push(0);
        }
        for (&key, s) in &self.surfaces {
            b.extend(key.x.to_le_bytes());
            b.extend(key.z.to_le_bytes());
            b.extend(s.last.to_le_bytes());
            for c in &s.cells {
                b.extend(c.wet.to_le_bytes());
                b.extend(c.snow.to_le_bytes());
            }
        }
        b.extend(digest(&b).to_le_bytes());
        b
    }
    pub fn load(data: &[u8]) -> Result<Self, SaveError> {
        if !(HEADER + 8..=HEADER + 68 + MAX_RECORDS * RECORD + 8).contains(&data.len()) {
            return Err(SaveError::Format);
        }
        let (mut p, checksum) = data.split_at(data.len() - 8);
        if p.get(..4) != Some(MAGIC) {
            return Err(SaveError::Format);
        }
        if u64::from_le_bytes(checksum.try_into().expect("tamanho fixo")) != digest(p) {
            return Err(SaveError::Corruption);
        }
        let _ = get::<4>(&mut p)?;
        if u16::from_le_bytes(get(&mut p)?) != VERSION {
            return Err(SaveError::Version);
        }
        let mut s = Self::new(
            u64::from_le_bytes(get(&mut p)?),
            u64::from_le_bytes(get(&mut p)?),
        );
        let num = u32::from_le_bytes(get(&mut p)?) as usize;
        if num > MAX_RECORDS {
            return Err(SaveError::Format);
        }
        s.listener = match get::<1>(&mut p)?[0] {
            0 => Smoothed::default(),
            1 => {
                let ms = u64::from_le_bytes(get(&mut p)?);
                let mut a = [0.0; 15];
                for f in &mut a {
                    *f = float(&mut p)?;
                }
                if ms > s.ms {
                    return Err(SaveError::Invalid);
                }
                let v = Environment::from_floats(a).ok_or(SaveError::Invalid)?;
                Smoothed {
                    current: Some((ms, v)),
                }
            }
            _ => return Err(SaveError::Format),
        };
        if p.len() != num * RECORD {
            return Err(SaveError::Format);
        }
        for _ in 0..num {
            let key = ChunkKey {
                x: i32::from_le_bytes(get(&mut p)?),
                z: i32::from_le_bytes(get(&mut p)?),
            };
            let ms = u64::from_le_bytes(get(&mut p)?);
            if ms > s.ms || key.center(CELLS - 1).is_none() {
                return Err(SaveError::Invalid);
            }
            let mut cells = [Cell::default(); CELLS];
            for c in &mut cells {
                let (wet, snow) = (float(&mut p)?, float(&mut p)?);
                if !(0.0..=1.0).contains(&wet) || !(0.0..=1.0).contains(&snow) {
                    return Err(SaveError::Invalid);
                }
                *c = Cell { wet, snow };
            }
            if s.surfaces
                .insert(key, Surface { last: ms, cells })
                .is_some()
            {
                return Err(SaveError::Invalid);
            }
        }
        Ok(s)
    }
}
