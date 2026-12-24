//! Envelope exclusivo dos mundos experimentais. O perfil interno mantém
//! versão e checksum intactos. Inimigos transitórios voltam à fila no load.
use super::*;
use crate::camara_desafio::{plano, Ciclo, Estado, RECARGA};
pub(super) const VERSION: u32 = u32::from_le_bytes(*b"CAM1");
pub(super) fn wrap(base: Vec<u8>, world: &World, others: &[(&World, &SaveExtras<'_>)]) -> Vec<u8> {
    let Some(w) = std::iter::once(world)
        .chain(others.iter().map(|o| o.0))
        .find(|w| w.dimension == Dimension::Overworld)
    else {
        return base;
    };
    let e = &w.camaras;
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend((base.len() as u64).to_le_bytes());
    out.extend(base);
    out.push(e.pressagio as u8);
    out.extend(e.agouro.to_le_bytes());
    for (&(x, z), c) in &e.salas {
        out.extend(x.to_le_bytes());
        out.extend(z.to_le_bytes());
        out.extend(c.recarga_em(e.tick).to_le_bytes());
        out.extend((c.restantes + c.vivos).to_le_bytes());
        out.extend(c.pausa.to_le_bytes());
        out.push(c.sombrio as u8);
        out.push(c.participantes.len() as u8);
        for id in &c.participantes {
            out.extend(id.to_le_bytes())
        }
        out.extend((c.abertos.len() as u32).to_le_bytes());
        for &(escuro, id) in &c.abertos {
            out.push(escuro as u8);
            out.extend(id.to_le_bytes());
        }
    }
    out.extend(crc32(&out).to_le_bytes());
    out
}
fn take<'a>(b: &mut &'a [u8], n: usize) -> Result<&'a [u8], SaveError> {
    let (a, r) = b.split_at_checked(n).ok_or(SaveError::Truncated)?;
    *b = r;
    Ok(a)
}
fn flag(b: &mut &[u8]) -> Result<bool, SaveError> {
    match take(b, 1)?[0] {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(SaveError::CorruptChunk),
    }
}
pub(super) fn open(data: &[u8]) -> Result<SaveGame, SaveError> {
    if data.len() < 20 {
        return Err(SaveError::Truncated);
    }
    let (body, crc) = data.split_at(data.len() - 4);
    if crc32(body).to_le_bytes() != crc {
        return Err(SaveError::ChecksumMismatch);
    }
    let mut b = &body[8..];
    macro_rules! read {
        ($t:ty) => {
            <$t>::from_le_bytes(take(&mut b, std::mem::size_of::<$t>())?.try_into().unwrap())
        };
    }
    let n = usize::try_from(read!(u64)).map_err(|_| SaveError::CorruptChunk)?;
    let inner = take(&mut b, n)?;
    if save_version_of(inner) == Some(VERSION) {
        return Err(SaveError::CorruptChunk);
    }
    // CTS1 e sempre o mais externo; dentro do CAM1 e recusado.
    #[cfg(feature = "qa-cidade-ancestral")]
    if save_version_of(inner) == Some(super::cidade::VERSAO) {
        return Err(SaveError::CorruptChunk);
    }
    let mut g = game_from_bytes(inner)?;
    let w = std::iter::once(&mut g.world)
        .chain(g.others.iter_mut().map(|o| &mut o.world))
        .find(|w| w.dimension == Dimension::Overworld)
        .ok_or(SaveError::CorruptChunk)?;
    let mut e = Estado {
        pressagio: flag(&mut b)?,
        agouro: read!(u32),
        ..Default::default()
    };
    if e.agouro > 12000 {
        return Err(SaveError::CorruptChunk);
    }
    while !b.is_empty() {
        let (x, z) = (read!(i32), read!(i32));
        let p = plano(w.seed, x.div_euclid(16), z.div_euclid(16)).0;
        let mut c = Ciclo {
            espera: read!(u32),
            restantes: read!(u16),
            pausa: read!(u16),
            sombrio: flag(&mut b)?,
            ..Default::default()
        };
        let n = read!(u8);
        if (x, z) != (p.x, p.z)
            || n > 64
            || c.espera > RECARGA
            || c.pausa > 40
            || c.restantes > 6 + 2 * n as u16
            || (n == 0) != (c.restantes == 0)
            || c.espera > 0 && n != 0
        {
            return Err(SaveError::CorruptChunk);
        }
        for _ in 0..n {
            if !c.participantes.insert(read!(u64)) {
                return Err(SaveError::CorruptChunk);
            }
        }
        for _ in 0..read!(u32) {
            if !c.abertos.insert((flag(&mut b)?, read!(u64))) {
                return Err(SaveError::CorruptChunk);
            }
        }
        if e.salas.insert((x, z), c).is_some() {
            return Err(SaveError::CorruptChunk);
        }
    }
    w.camaras = e;
    Ok(g)
}
