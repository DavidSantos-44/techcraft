use super::*;
use crate::masmorra::{Gerador, Peixe, TipoGerador, MAX_PEIXES, TIPOS};
pub(super) const VERSAO: u32 = u32::from_le_bytes(*b"MSR1");
pub(super) fn gravar(mut b: Vec<u8>, w: &World, outros: &[(&World, &SaveExtras)]) -> Vec<u8> {
    let Some(w) = std::iter::once(w)
        .chain(outros.iter().map(|p| p.0))
        .find(|w| w.dimension == Dimension::Overworld)
    else {
        return b;
    };
    let e = &w.masmorra;
    if !e.perfil && e.geradores.is_empty() && e.peixes.is_empty() && e.registros.is_empty() {
        return b;
    }
    b.truncate(b.len() - 4);
    let inicio = b.len();
    b.extend((e.geradores.len() as u32).to_le_bytes());
    for (&(x, z, y), g) in &e.geradores {
        for v in [x, z, y] {
            b.extend(v.to_le_bytes())
        }
        b.push(match g.tipo{TipoGerador::Mob(m)=>TIPOS.iter().position(|&t|t==m).unwrap_or(255)as u8,TipoGerador::PeixePrata=>4});
        b.extend(g.espera.to_le_bytes());
        b.extend(g.onda.to_le_bytes());
    }
    b.push(e.peixes.len() as u8);
    for p in &e.peixes {
        for v in [p.pos.x, p.pos.y, p.pos.z, p.vida] {
            b.extend(v.to_le_bytes())
        }
        b.extend([p.pausa, p.ocioso]);
    }
    b.extend((e.registros.len() as u16).to_le_bytes());
    for (tipo, r, tiro) in &e.registros {
        b.push(*tipo);
        b.extend(tiro.to_le_bytes());
        crate::cave_spider::encode(std::slice::from_ref(r), &mut b);
    }
    b.extend(((b.len() - inicio) as u32).to_le_bytes());
    b.extend_from_within(4..8);
    b[4..8].copy_from_slice(&VERSAO.to_le_bytes());
    b.extend(crc32(&b).to_le_bytes());
    b
}
pub(super) fn ler(b: &[u8]) -> Result<SaveGame, SaveError> {
    let erro = || SaveError::CorruptChunk;
    if b.len() < 27 || crc32(&b[..b.len() - 4]).to_le_bytes() != b[b.len() - 4..] {
        return Err(erro());
    }
    let fim = b.len() - 12;
    let tam = u32::from_le_bytes(b[fim..fim + 4].try_into().unwrap()) as usize;
    let n = fim.checked_sub(tam).filter(|&v| v >= 8).ok_or_else(erro)?;
    let anterior = u32::from_le_bytes(b[fim + 4..fim + 8].try_into().unwrap());
    if anterior == VERSAO || !supported_disk_version(anterior) {
        return Err(erro());
    }
    let mut base = b[..n].to_vec();
    base[4..8].copy_from_slice(&anterior.to_le_bytes());
    base.extend(crc32(&base).to_le_bytes());
    // Sem a checagem de claim do tridente: quem certifica e o
    // envelope TRI1 mais externo, ou a checagem final de
    // game_from_bytes quando nao ha TRI1.
    let mut jogo = game_from_bytes_sem_tridente(&base)?;
    let w = std::iter::once(&mut jogo.world)
        .chain(jogo.others.iter_mut().map(|o| &mut o.world))
        .find(|w| w.dimension == Dimension::Overworld)
        .ok_or_else(erro)?;
    w.masmorra.perfil = true;
    let mut r = Reader {
        data: &b[n..fim],
        at: 0,
    };
    let num = r.u32()? as usize;
    if num > tam / 19 {
        return Err(erro());
    }
    for _ in 0..num {
        let (x, z, y) = (r.i32()?, r.i32()?, r.i32()?);
        let codigo=r.u8()?;
        let tipo=if codigo==4{TipoGerador::PeixePrata}else{TipoGerador::Mob(*TIPOS.get(codigo as usize).ok_or_else(erro)?) };
        let g = Gerador {
            tipo,
            espera: r.u16()?,
            onda: r.u32()?,
        };
        if x.unsigned_abs() > 30_000_010
            || z.unsigned_abs() > 30_000_010
            || !(0..crate::chunk::WORLD_HEIGHT).contains(&y)
            || g.espera > 120
            || (tipo==TipoGerador::PeixePrata&&!crate::masmorra::portal_pos(w.seed,IVec3::new(x,y,z)))
            || w.masmorra.geradores.insert((x, z, y), g).is_some()
        {
            return Err(erro());
        }
    }
    let num = r.u8()? as usize;
    if num > MAX_PEIXES {
        return Err(erro());
    }
    for _ in 0..num {
        let pos = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
        let p = Peixe {
            pos,
            vida: r.f32()?,
            pausa: r.u8()?,
            ocioso: r.u8()?,
        };
        if !(pos.length() < 5e7 && p.vida > 0. && p.vida <= 8.) || p.pausa > 4 || p.ocioso > 12 {
            return Err(erro());
        }
        w.masmorra.peixes.push(p)
    }
    let num = r.u16()?;
    if num > 128 {
        return Err(erro());
    }
    let mut ids = std::collections::HashSet::new();
    for _ in 0..num {
        let i = r.u8()?;
        let tiro = r.f32()?;
        if i >= 3 || !tiro.is_finite() {
            return Err(erro());
        }
        let mut corpo = crate::cave_spider::Reader {
            bytes: r.data,
            at: r.at,
        };
        let linhas = corpo.records_for(crate::mobs::mob_def(TIPOS[i as usize]).max_health)?;
        if linhas.len() != 1 || !ids.insert(linhas[0].id) {
            return Err(erro());
        }
        r.at = corpo.at;
        w.masmorra.registros.push((i, linhas[0], tiro));
    }
    if r.at != r.data.len() {
        return Err(erro());
    }
    Ok(jogo)
}
