//! Extensão condicional da superfície. O arquivo interno preserva o codec da base.
use super::*;
use crate::mansao::{Estado, Guarda, Invasao, LIMITE, TIPOS};
pub(super) const VERSAO: u32 = u32::from_le_bytes(*b"MSA1");
pub(super) fn gravar(mut b: Vec<u8>, w: &World, outros: &[(&World, &SaveExtras)]) -> Vec<u8> {
    let Some(m) = std::iter::once(w)
        .chain(outros.iter().map(|p| p.0))
        .find(|w| w.dimension == Dimension::Overworld)
    else {
        return b;
    };
    let e = &m.mansao;
    if e.residentes == 0
        && e.guardas.is_empty()
        && e.invasao.is_none()
        && e.heroi == 0
        && e.pressagio == 0
        && !e.derrota
    {
        return b;
    }
    b.truncate(b.len() - 4);
    let inicio = b.len();
    b.extend(e.residentes.to_le_bytes());
    for x in [e.pressagio, e.heroi, e.relogio] {
        b.extend(x.to_le_bytes())
    }
    b.extend([e.derrota as u8, e.invasao.is_some() as u8]);
    if let Some(r) = &e.invasao {
        for x in [r.centro.x, r.centro.y, r.centro.z] {
            b.extend(x.to_le_bytes())
        }
        b.extend([r.onda, r.total, r.espera, r.inicial]);
        b.extend(r.bruxa.unwrap_or(0).to_le_bytes());
    }
    b.push(e.guardas.len() as u8);
    for g in &e.guardas {
        b.extend([
            g.tipo as u8,
            g.capitao as u8,
            g.onda as u8,
            g.patrulha as u8,
        ]);
        for x in [g.pos.x, g.pos.y, g.pos.z, g.vida, g.yaw] {
            b.extend(x.to_le_bytes())
        }
        for x in [g.recarga, g.tempo, g.brilho] {
            b.extend(x.to_le_bytes())
        }
    }
    b.extend(((b.len() - inicio) as u32).to_le_bytes());
    b.extend_from_within(4..8);
    b[4..8].copy_from_slice(&VERSAO.to_le_bytes());
    b.extend(crc32(&b).to_le_bytes());
    b
}
struct Dados<'a>(&'a [u8]);
impl Dados<'_> {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], SaveError> {
        let v = self
            .0
            .get(..N)
            .ok_or(SaveError::Truncated)?
            .try_into()
            .unwrap();
        self.0 = &self.0[N..];
        Ok(v)
    }
    fn flag(&mut self) -> Result<bool, SaveError> {
        match self.bytes()? {
            [0] => Ok(false),
            [1] => Ok(true),
            _ => Err(SaveError::CorruptChunk),
        }
    }
    fn inteiro(&mut self) -> Result<u32, SaveError> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }
    fn curto(&mut self) -> Result<u16, SaveError> {
        Ok(u16::from_le_bytes(self.bytes()?))
    }
    fn real(&mut self) -> Result<f32, SaveError> {
        let x = f32::from_le_bytes(self.bytes()?);
        if x.is_finite() && x.abs() <= 30_000_000. {
            Ok(x)
        } else {
            Err(SaveError::CorruptChunk)
        }
    }
}
pub(super) fn ler(data: &[u8]) -> Result<SaveGame, SaveError> {
    if data.len() < 20 {
        return Err(SaveError::Truncated);
    }
    let f = data.len() - 12;
    if crc32(&data[..f + 8]).to_le_bytes() != data[f + 8..] {
        return Err(SaveError::ChecksumMismatch);
    }
    let n = u32::from_le_bytes(data[f..f + 4].try_into().unwrap()) as usize;
    let v = &data[f + 4..f + 8];
    if n > f - 8 || n > 41 + LIMITE * 30 || v == VERSAO.to_le_bytes() {
        return Err(SaveError::CorruptChunk);
    }
    let mut d = Dados(&data[f - n..f]);
    let mut e = Estado {
        residentes: d.curto()?,
        pressagio: d.inteiro()?,
        heroi: d.inteiro()?,
        relogio: d.inteiro()?,
        derrota: d.flag()?,
        ..Default::default()
    };
    if e.residentes > 511 || e.heroi > 24000 || e.pressagio > 60000 {
        return Err(SaveError::CorruptChunk);
    }
    if d.flag()? {
        let centro = crate::math::IVec3::new(
            d.inteiro()? as i32,
            d.inteiro()? as i32,
            d.inteiro()? as i32,
        );
        let [onda, total, espera, inicial] = d.bytes()?;
        let id = u64::from_le_bytes(d.bytes()?);
        if !matches!(total, 3 | 5 | 7)
            || onda > total
            || espera > 3
            || inicial > 12
            || centro.x.unsigned_abs() > 30_000_000
            || centro.z.unsigned_abs() > 30_000_000
            || !(0..256).contains(&centro.y)
        {
            return Err(SaveError::CorruptChunk);
        }
        e.invasao = Some(Invasao {
            centro,
            onda,
            total,
            espera,
            inicial,
            bruxa: (id != 0).then_some(id),
        });
    }
    let [q] = d.bytes()?;
    if q as usize > LIMITE {
        return Err(SaveError::CorruptChunk);
    }
    for _ in 0..q {
        let [k] = d.bytes()?;
        let tipo = *TIPOS.get(k as usize).ok_or(SaveError::CorruptChunk)?;
        let (capitao, onda, patrulha) = (d.flag()?, d.flag()?, d.flag()?);
        let pos = crate::math::Vec3::new(d.real()?, d.real()?, d.real()?);
        let (vida, yaw, recarga, tempo, brilho) =
            (d.real()?, d.real()?, d.curto()?, d.curto()?, d.curto()?);
        if vida <= 0.
            || vida > 90.
            || recarga > 70
            || tempo > 250
            || brilho > 60
            || onda && e.invasao.is_none()
        {
            return Err(SaveError::CorruptChunk);
        }
        e.guardas.push(Guarda {
            tipo,
            capitao,
            onda,
            patrulha,
            pos,
            vida,
            yaw,
            recarga,
            tempo,
            brilho,
        });
    }
    if !d.0.is_empty() {
        return Err(SaveError::CorruptChunk);
    }
    let mut base = data[..f - n].to_vec();
    base[4..8].copy_from_slice(v);
    base.extend(crc32(&base).to_le_bytes());
    let mut jogo = game_from_bytes(&base)?;
    let w = std::iter::once(&mut jogo.world)
        .chain(jogo.others.iter_mut().map(|o| &mut o.world))
        .find(|w| w.dimension == Dimension::Overworld)
        .ok_or(SaveError::CorruptChunk)?;
    w.mansao = e;
    Ok(jogo)
}
