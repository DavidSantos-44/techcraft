//! Perfil experimental independente. Os blocos continuam no codec de chunks.
//! O rodapé guarda somente o estado ativo do Overworld e a versão interna.
//! Envelope CTS1 e o mais externo: CTS1 -> CAM1 (camaras QA) ->
//! v120 -> v119 -> v118 -> v116 -> v115 -> v114 -> resto/v113.
//! Sem qa-cidade-ancestral este modulo nem compila e o CTS1 e
//! recusado como versao nao suportada.
use super::*;
use crate::cidade_ancestral::{
    guardiao::{Guardiao, Interesse, VIDA},
    Estado, Pulso,
};
pub(super) const VERSAO: u32 = u32::from_le_bytes(*b"CTS1");

fn vetor(b: &mut Vec<u8>, v: Vec3) {
    for f in [v.x, v.y, v.z] {
        b.extend(f.to_le_bytes());
    }
}
pub(super) fn gravar(
    mut b: Vec<u8>,
    world: &World,
    others: &[(&World, &SaveExtras<'_>)],
) -> Vec<u8> {
    let Some(w) = std::iter::once(world)
        .chain(others.iter().map(|o| o.0))
        .find(|w| w.dimension == Dimension::Overworld)
    else {
        return b;
    };
    let e = &w.cidade;
    let versao = b[4..8].to_vec();
    b.truncate(b.len() - 4);
    let inicio = b.len();
    b.extend(versao);
    b.push(e.avisos);
    for n in [e.decaimento, e.intervalo, e.trevas] {
        b.extend(n.to_le_bytes())
    }
    b.push(e.pulsos.len() as u8);
    for p in &e.pulsos {
        for n in [p.pos.x, p.pos.y, p.pos.z] {
            b.extend(n.to_le_bytes())
        }
        b.extend([p.forca, p.frequencia, p.ticks]);
    }
    b.push(e.guardiao.is_some() as u8);
    if let Some(g) = &e.guardiao {
        vetor(&mut b, g.pos);
        b.extend(g.vida.to_le_bytes());
        b.extend(g.yaw.to_le_bytes());
        b.extend(g.idade.to_le_bytes());
        b.extend(g.silencio.to_le_bytes());
        b.extend(g.espera.to_le_bytes());
        b.extend([g.emergindo, g.ferido, g.alvos.len() as u8]);
        for a in &g.alvos {
            b.extend(a.id.to_le_bytes());
            vetor(&mut b, a.local);
            b.push(a.ira)
        }
    }
    // Gritadores nascidos de catalisador (nao invocam o guardiao).
    b.extend((e.gritadores_sem_invocacao.len() as u32).to_le_bytes());
    for p in &e.gritadores_sem_invocacao {
        for n in [p.x, p.y, p.z] {
            b.extend(n.to_le_bytes())
        }
    }
    b.extend(((b.len() - inicio) as u32).to_le_bytes());
    b[4..8].copy_from_slice(&VERSAO.to_le_bytes());
    b.extend(crc32(&b).to_le_bytes());
    b
}
struct Leitor<'a>(&'a [u8]);
impl Leitor<'_> {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], SaveError> {
        let (a, b) = self.0.split_at_checked(N).ok_or(SaveError::Truncated)?;
        self.0 = b;
        Ok(a.try_into().unwrap())
    }
    fn byte(&mut self, max: u8) -> Result<u8, SaveError> {
        let v = self.bytes::<1>()?[0];
        if v > max {
            return Err(SaveError::CorruptChunk);
        }
        Ok(v)
    }
    fn curto(&mut self, max: u16) -> Result<u16, SaveError> {
        let v = u16::from_le_bytes(self.bytes()?);
        if v > max {
            return Err(SaveError::CorruptChunk);
        }
        Ok(v)
    }
    fn real(&mut self) -> Result<f32, SaveError> {
        let v = f32::from_le_bytes(self.bytes()?);
        if !v.is_finite() || v.abs() > 30_000_000. {
            return Err(SaveError::CorruptChunk);
        }
        Ok(v)
    }
    fn vetor(&mut self) -> Result<Vec3, SaveError> {
        Ok(Vec3::new(self.real()?, self.real()?, self.real()?))
    }
}
pub(super) fn ler(data: &[u8]) -> Result<SaveGame, SaveError> {
    if data.len() < 16 {
        return Err(SaveError::Truncated);
    }
    let (corpo, crc) = data.split_at(data.len() - 4);
    if crc32(corpo).to_le_bytes() != crc {
        return Err(SaveError::ChecksumMismatch);
    }
    let fim = corpo.len() - 4;
    let n = u32::from_le_bytes(corpo[fim..].try_into().unwrap()) as usize;
    let inicio = fim
        .checked_sub(n)
        .filter(|&i| i >= 8)
        .ok_or(SaveError::CorruptChunk)?;
    let mut l = Leitor(&corpo[inicio..fim]);
    let v = l.bytes::<4>()?;
    if u32::from_le_bytes(v) == VERSAO {
        return Err(SaveError::CorruptChunk);
    }
    let mut e = Estado {
        avisos: l.byte(4)?,
        decaimento: l.curto(12000)?,
        intervalo: l.curto(200)?,
        trevas: l.curto(240)?,
        ..Default::default()
    };
    for _ in 0..l.byte(64)? {
        let pos = IVec3::new(
            i32::from_le_bytes(l.bytes()?),
            i32::from_le_bytes(l.bytes()?),
            i32::from_le_bytes(l.bytes()?),
        );
        let p = Pulso {
            pos,
            forca: l.byte(15)?,
            frequencia: l.byte(13)?,
            ticks: l.byte(40)?,
        };
        if p.forca == 0
            || p.ticks == 0
            || !matches!(p.frequencia, 1 | 2 | 3 | 6 | 7 | 10 | 12 | 13)
            || !(0..crate::chunk::WORLD_HEIGHT).contains(&pos.y)
            || pos.x.unsigned_abs() > 30000000
            || pos.z.unsigned_abs() > 30000000
            || e.pulsos.iter().any(|a| a.pos == pos)
        {
            return Err(SaveError::CorruptChunk);
        }
        e.pulsos.push(p)
    }
    if l.byte(1)? == 1 {
        let mut g = Guardiao {
            pos: l.vetor()?,
            vida: l.real()?,
            yaw: l.real()?,
            idade: u32::from_le_bytes(l.bytes()?),
            silencio: l.curto(1259)?,
            espera: l.curto(60)?,
            emergindo: l.byte(60)?,
            ferido: l.byte(8)?,
            alvos: vec![],
        };
        if g.vida <= 0.
            || g.vida > VIDA
            || !(0.0..crate::chunk::WORLD_HEIGHT as f32).contains(&g.pos.y)
        {
            return Err(SaveError::CorruptChunk);
        }
        for _ in 0..l.byte(8)? {
            let a = Interesse {
                id: u64::from_le_bytes(l.bytes()?),
                local: l.vetor()?,
                ira: l.byte(150)?,
            };
            if a.ira == 0 || g.alvos.iter().any(|o| o.id == a.id) {
                return Err(SaveError::CorruptChunk);
            }
            g.alvos.push(a);
        }
        e.guardiao = Some(g)
    }
    let n = u32::from_le_bytes(l.bytes()?);
    if n > 65536 {
        return Err(SaveError::CorruptChunk);
    }
    for _ in 0..n {
        let p = IVec3::new(
            i32::from_le_bytes(l.bytes()?),
            i32::from_le_bytes(l.bytes()?),
            i32::from_le_bytes(l.bytes()?),
        );
        if !(0..crate::chunk::WORLD_HEIGHT).contains(&p.y)
            || p.x.unsigned_abs() > 30000000
            || p.z.unsigned_abs() > 30000000
            || e.gritadores_sem_invocacao.contains(&p)
        {
            return Err(SaveError::CorruptChunk);
        }
        e.gritadores_sem_invocacao.push(p);
    }
    if !l.0.is_empty() {
        return Err(SaveError::CorruptChunk);
    }
    let mut base = corpo[..inicio].to_vec();
    base[4..8].copy_from_slice(&v);
    base.extend(crc32(&base).to_le_bytes());
    let mut g = game_from_bytes(&base)?;
    let w = std::iter::once(&mut g.world)
        .chain(g.others.iter_mut().map(|o| &mut o.world))
        .find(|w| w.dimension == Dimension::Overworld)
        .ok_or(SaveError::CorruptChunk)?;
    w.cidade = e;
    Ok(g)
}
