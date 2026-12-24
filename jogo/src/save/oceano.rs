use super::*;
pub(super) const VERSAO: u32 = u32::from_le_bytes(*b"OCN1");
// Mesmo envelope para saves com dimensões inativas. O conteúdo interno
// continua sendo responsabilidade do codec anterior (incluindo baús).
pub(super) fn gravar(mut b: Vec<u8>, w: &World, outros: &[(&World, &SaveExtras)]) -> Vec<u8> {
    let Some(m) = std::iter::once(w)
        .chain(outros.iter().map(|p| p.0))
        .find(|w| w.dimension == Dimension::Overworld)
    else {
        return b;
    };
    let e = &m.oceano;
    if !e.visitado && e.mortos == 0 && e.fadiga == 0 && e.lancado.is_none() {
        return b;
    }
    b.truncate(b.len() - 4);
    b.extend(e.mortos.to_le_bytes());
    b.extend(e.fadiga.to_le_bytes());
    let inicio = b.len();
    if let Some((s, t)) = e.lancado {
        write_slot(&mut b, Some(s));
        write_ground_state(&mut b, t.pos, t.passo, t.restante as f32, 0.);
    }
    b.push((b.len() - inicio) as u8);
    b.extend_from_within(4..8);
    b[4..8].copy_from_slice(&VERSAO.to_le_bytes());
    b.extend(crc32(&b).to_le_bytes());
    b
}
pub(super) fn ler(b: &[u8]) -> Result<SaveGame, SaveError> {
    if b.len() < 24 || crc32(&b[..b.len() - 4]).to_le_bytes() != b[b.len() - 4..] {
        return Err(SaveError::CorruptChunk);
    }
    let fim = b.len() - 8;
    let n = fim
        .checked_sub(5 + b[fim - 1] as usize)
        .filter(|n| *n >= 8)
        .ok_or(SaveError::CorruptChunk)?;
    let mut r = Reader {
        data: &b[n + 4..fim - 1],
        at: 0,
    };
    let lancado = if r.data.is_empty() {
        None
    } else {
        let s = r.slot(5)?.ok_or(SaveError::CorruptChunk)?;
        let (pos, passo, vida, zero) = read_ground_state(&mut r)?;
        let mut canon = vec![];
        write_slot(&mut canon, Some(s));
        if r.at != r.data.len()
            || !r.data.starts_with(&canon)
            || s.item != crate::oceano::TRIDENTE
            || s.count != 1
            || !s
                .durability
                .is_some_and(|d| d > 0 && d <= crate::oceano::DURABILIDADE)
            || !(pos.length() < 1e8 && passo.length() <= 4.)
            || !(0.0..=20.).contains(&vida)
            || vida.fract() != 0.
            || zero != 0.
        {
            return Err(SaveError::CorruptChunk);
        }
        Some((
            s,
            crate::oceano::Tiro {
                pos,
                passo,
                restante: vida as u8,
            },
        ))
    };
    let mortos = u16::from_le_bytes(b[n..n + 2].try_into().unwrap());
    let fadiga = u16::from_le_bytes(b[n + 2..n + 4].try_into().unwrap());
    let anterior = u32::from_le_bytes(b[fim..fim + 4].try_into().unwrap());
    if mortos > 4095 || fadiga > 800 || anterior == VERSAO || !supported_disk_version(anterior) {
        return Err(SaveError::CorruptChunk);
    }
    let mut base = b[..n].to_vec();
    base[4..8].copy_from_slice(&anterior.to_le_bytes());
    base.extend(crc32(&base).to_le_bytes());
    let mut jogo = game_from_bytes(&base)?;
    let w = std::iter::once(&mut jogo.world)
        .chain(jogo.others.iter_mut().map(|o| &mut o.world))
        .find(|w| w.dimension == Dimension::Overworld)
        .ok_or(SaveError::CorruptChunk)?;
    w.oceano.visitado = true;
    w.oceano.lancado = lancado;
    w.oceano.mortos = mortos;
    w.oceano.fadiga = fadiga;
    Ok(jogo)
}
