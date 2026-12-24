//! Extensão opcional no fim do save. Só envolve mundos que têm estado novo.
use super::*;
use crate::bastiao::{Animal, Estado, Tipo, ESPECIES, LIMITE};
pub(super) const VERSAO: u32 = u32::from_le_bytes(*b"BST1");
pub(super) fn gravar(mut b: Vec<u8>, w: &World, outros: &[(&World, &SaveExtras)]) -> Vec<u8> {
    let mut dados = vec![];
    for mundo in std::iter::once(w).chain(outros.iter().map(|o| o.0)) {
        let e = &mundo.bastiao;
        if e.visitados == 0 && e.sorte == 0 && e.animais.is_empty() && e.recarga == 0 {
            continue;
        }
        dados.push(mundo.dimension.id());
        dados.extend(e.visitados.to_le_bytes());
        dados.extend(e.sorte.to_le_bytes());
        dados.extend(e.recarga.to_le_bytes());
        dados.push(e.animais.len() as u8);
        for a in &e.animais {
            dados.extend([a.tipo as u8, a.sela as u8]);
            for f in [a.pos.x, a.pos.y, a.pos.z, a.vida, a.yaw] {
                dados.extend(f.to_le_bytes())
            }
            for t in [a.ira, a.troca, a.fora, a.espera, a.medo] {
                dados.extend(t.to_le_bytes())
            }
        }
    }
    if dados.is_empty() {
        return b;
    }
    let n = dados.len() as u32;
    b.truncate(b.len() - 4);
    b.extend(dados);
    b.extend(n.to_le_bytes());
    let anterior = b[4..8].to_vec();
    b.extend(anterior);
    b[4..8].copy_from_slice(&VERSAO.to_le_bytes());
    b.extend(crc32(&b).to_le_bytes());
    b
}
fn tomar<const N: usize>(d: &mut &[u8]) -> Result<[u8; N], SaveError> {
    let v = d.get(..N).ok_or(SaveError::Truncated)?.try_into().unwrap();
    *d = &d[N..];
    Ok(v)
}
pub(super) fn ler(d: &[u8]) -> Result<SaveGame, SaveError> {
    let erro = SaveError::CorruptChunk;
    if d.len() < 20 {
        return Err(SaveError::Truncated);
    }
    let f = d.len() - 12;
    if crc32(&d[..f + 8]).to_le_bytes() != d[f + 8..] {
        return Err(SaveError::ChecksumMismatch);
    }
    let n = u32::from_le_bytes(d[f..f + 4].try_into().unwrap()) as usize;
    let v = &d[f + 4..f + 8];
    if n > f - 8 || n > 3 * (16 + 32 * LIMITE) || v == VERSAO.to_le_bytes() {
        return Err(erro);
    }
    let mut base = d[..f - n].to_vec();
    base[4..8].copy_from_slice(v);
    base.extend(crc32(&base).to_le_bytes());
    let mut jogo = game_from_bytes(&base)?;
    let mut dados = &d[f - n..f];
    let mut vistos = vec![];
    while !dados.is_empty() {
        let [id] = tomar(&mut dados)?;
        if vistos.contains(&id) {
            return Err(erro);
        }
        vistos.push(id);
        let mundo = std::iter::once(&mut jogo.world)
            .chain(jogo.others.iter_mut().map(|o| &mut o.world))
            .find(|w| w.dimension.id() == id)
            .ok_or(SaveError::CorruptChunk)?;
        let mut e = Estado {
            visitados: u32::from_le_bytes(tomar(&mut dados)?),
            sorte: u64::from_le_bytes(tomar(&mut dados)?),
            recarga: u16::from_le_bytes(tomar(&mut dados)?),
            ..Default::default()
        };
        let [q] = tomar(&mut dados)?;
        if q as usize > LIMITE || e.recarga > 160 {
            return Err(erro);
        }
        for _ in 0..q {
            let [k, s] = tomar(&mut dados)?;
            let tipo = *ESPECIES.get(k as usize).ok_or(SaveError::CorruptChunk)?;
            if s > 1 || s == 1 && tipo != Tipo::Montaria {
                return Err(erro);
            }
            let mut valores = [0.; 5];
            for v in &mut valores {
                *v = f32::from_le_bytes(tomar(&mut dados)?);
                if !v.is_finite() || v.abs() > 30_000_000. {
                    return Err(erro);
                }
            }
            let [x, y, z, vida, yaw] = valores;
            let mut tempos = [0; 5];
            for t in &mut tempos {
                *t = u16::from_le_bytes(tomar(&mut dados)?)
            }
            let [ira, troca, fora, espera, medo] = tempos;
            if vida <= 0.
                || vida > 50.
                || ira > 300
                || troca > 60
                || fora > 150
                || espera > 13
                || medo > 20
                || troca > 0 && tipo != Tipo::Comum
            {
                return Err(erro);
            }
            e.animais.push(Animal {
                tipo,
                pos: crate::math::Vec3::new(x, y, z),
                vida,
                yaw,
                ira,
                troca,
                fora,
                espera,
                medo,
                brilho: 0,
                sela: s == 1,
            });
        }
        mundo.bastiao = e;
    }
    Ok(jogo)
}
