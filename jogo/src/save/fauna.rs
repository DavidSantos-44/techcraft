//! Camada opcional. A frota e seus equipamentos continuam no registro nativo.
use super::*;
use crate::{
    cat_qa::{Cat, Pet},
    dye_palette::DyeColor,
    fauna::*,
};
use std::num::{NonZeroU32, NonZeroU64};
pub(super) const VERSAO: u32 = u32::from_le_bytes(*b"FAU1");
const ERRO: SaveError = SaveError::CorruptChunk;
fn escrever(b: &mut Vec<u8>, p: Vec3) {
    for f in [p.x, p.y, p.z] {
        b.extend(f.to_le_bytes())
    }
}
pub(super) fn gravar(mut b: Vec<u8>, w: &World, outros: &[(&World, &SaveExtras)]) -> Vec<u8> {
    let mut inicio = None;
    for w in std::iter::once(w).chain(outros.iter().map(|p| p.0)) {
        let a = &w.fauna;
        if a.bichos.is_empty()
            && a.gatos.is_empty()
            && a.montarias.is_empty()
            && a.par.is_none()
            && a.intervalo <= 0.
        {
            continue;
        }
        if inicio.is_none() {
            b.truncate(b.len() - 4);
            inicio = Some(b.len());
        }
        b.push(w.dimension.id());
        b.extend(a.ciclo.to_le_bytes());
        b.extend(a.intervalo.to_le_bytes());
        let (id, t) = a.par.unwrap_or((0, 0.));
        b.extend(id.to_le_bytes());
        b.extend(t.to_le_bytes());
        b.push(a.bichos.len() as u8);
        for x in &a.bichos {
            b.extend([
                x.tipo as u8,
                x.cor,
                x.ombro as u8,
                x.dorme as u8,
                x.danca as u8,
            ]);
            escrever(&mut b, x.pos);
            b.extend(x.vida.to_le_bytes());
            b.extend(x.tempo.to_le_bytes());
            b.extend(x.dono.map_or(0, NonZeroU64::get).to_le_bytes())
        }
        b.push(a.gatos.len() as u8);
        for g in &a.gatos {
            let c = g.gato;
            b.extend(c.id().get().to_le_bytes());
            escrever(&mut b, c.pos());
            b.extend([
                c.health(),
                g.coleira as u8,
                c.pet().is_some_and(|p| p.ordered_sit) as u8,
            ]);
            b.extend(c.pet().map_or(0, |p| p.owner.get()).to_le_bytes())
        }
        b.push(a.montarias.len() as u8);
        for m in &a.montarias {
            b.extend(m.id.to_le_bytes());
            b.extend([
                m.raca as u8,
                m.bau as u8,
                m.armadilha as u8,
                m.carga.len() as u8,
            ]);
            for s in &m.carga {
                write_slot(&mut b, Some(*s))
            }
        }
    }
    let Some(inicio) = inicio else { return b };
    b.extend(((b.len() - inicio) as u32).to_le_bytes());
    b.extend_from_within(4..8);
    b[4..8].copy_from_slice(&VERSAO.to_le_bytes());
    b.extend(crc32(&b).to_le_bytes());
    b
}
fn flag(r: &mut Reader) -> Result<bool, SaveError> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(ERRO),
    }
}
fn ponto(r: &mut Reader) -> Result<Vec3, SaveError> {
    let p = r.vec3_pos(0)?;
    if p.length() < 5e7 {
        Ok(p)
    } else {
        Err(ERRO)
    }
}
fn total(r: &mut Reader, max: usize) -> Result<usize, SaveError> {
    let n = r.u8()? as usize;
    if n > max {
        Err(ERRO)
    } else {
        Ok(n)
    }
}
pub(super) fn ler(b: &[u8]) -> Result<SaveGame, SaveError> {
    if b.len() < 24 || crc32(&b[..b.len() - 4]).to_le_bytes() != b[b.len() - 4..] {
        return Err(ERRO);
    }
    let fim = b.len() - 12;
    let tam = u32::from_le_bytes(b[fim..fim + 4].try_into().unwrap()) as usize;
    let n = fim
        .checked_sub(tam)
        .filter(|&n| n >= 8 && n < fim)
        .ok_or(ERRO)?;
    let anterior = u32::from_le_bytes(b[fim + 4..fim + 8].try_into().unwrap());
    if anterior == VERSAO || !supported_disk_version(anterior) {
        return Err(ERRO);
    }
    let mut base = b[..n].to_vec();
    base[4..8].copy_from_slice(&anterior.to_le_bytes());
    base.extend(crc32(&base).to_le_bytes());
    let mut jogo = game_from_bytes(&base)?;
    let mut r = Reader {
        data: &b[n..fim],
        at: 0,
    };
    let mut vistos = std::collections::HashSet::new();
    let reg = crate::item::ItemRegistry::new();
    while r.at < r.data.len() {
        let dim = r.u8()?;
        if !vistos.insert(dim) {
            return Err(ERRO);
        }
        let w = std::iter::once(&mut jogo.world)
            .chain(jogo.others.iter_mut().map(|o| &mut o.world))
            .find(|w| w.dimension.id() == dim)
            .ok_or(ERRO)?;
        let mut a = Fauna::default();
        a.ciclo = r.u32()?;
        a.intervalo = r.f32()?;
        let par = r.u32()?;
        let t = r.f32()?;
        if !(0.0..=300.).contains(&a.intervalo) || !(0.0..=30.).contains(&t) {
            return Err(ERRO);
        }
        if par != 0 {
            a.par = Some((par, t))
        }
        for _ in 0..total(&mut r, LIMITE)? {
            let tipo = match r.u8()? {
                0 => Tipo::Morcego,
                1 => Tipo::Papagaio,
                2 => Tipo::Jaguatirica,
                3 => Tipo::Endermite,
                _ => return Err(ERRO),
            };
            let cor = r.u8()?;
            let ombro = flag(&mut r)?;
            let dorme = flag(&mut r)?;
            let danca = flag(&mut r)?;
            let pos = ponto(&mut r)?;
            let vida = r.f32()?;
            let tempo = r.f32()?;
            let dono = NonZeroU64::new(r.u64()?);
            if cor >= 5
                || !(0.0..=10.).contains(&vida)
                || !tempo.is_finite()
                || tempo < 0.
                || ombro
                    && (tipo != Tipo::Papagaio
                        || dono.is_none()
                        || a.bichos.iter().any(|x| x.ombro))
                || dorme && tipo != Tipo::Morcego
            {
                return Err(ERRO);
            }
            a.bichos.push(Bicho {
                tipo,
                cor,
                ombro,
                dorme,
                danca,
                pos,
                vida,
                tempo,
                dono,
            });
        }
        for _ in 0..total(&mut r, GATOS)? {
            let id = NonZeroU32::new(r.u32()?).ok_or(ERRO)?;
            let p = ponto(&mut r)?;
            let vida = r.u8()?;
            let coleira = *DyeColor::ALL.get(r.u8()? as usize).ok_or(ERRO)?;
            let ordered_sit = flag(&mut r)?;
            let pet = NonZeroU64::new(r.u64()?).map(|owner| Pet { owner, ordered_sit });
            if a.gatos.iter().any(|g| g.gato.id() == id) || ordered_sit && pet.is_none() {
                return Err(ERRO);
            }
            a.gatos.push(Gato {
                gato: Cat::restaurar(id, p, vida, pet).ok_or(ERRO)?,
                coleira,
            });
        }
        for _ in 0..total(&mut r, LIMITE)? {
            let id = r.u32()?;
            let raca = match r.u8()? {
                0 => Raca::Burro,
                1 => Raca::Mula,
                2 => Raca::Esqueleto,
                3 => Raca::Zumbi,
                _ => return Err(ERRO),
            };
            if !w.horse_records().iter().any(|h| h.id == id) || !a.registrar(id, raca) {
                return Err(ERRO);
            }
            let m = a.montarias.last_mut().unwrap();
            m.bau = flag(&mut r)?;
            m.armadilha = flag(&mut r)?;
            if m.armadilha && raca != Raca::Esqueleto
                || m.bau && !matches!(raca, Raca::Burro | Raca::Mula)
            {
                return Err(ERRO);
            }
            for _ in 0..total(&mut r, if m.bau { 15 } else { 0 })? {
                let s = r.slot(5)?.ok_or(ERRO)?;
                if s.count > reg.get(s.item).ok_or(ERRO)?.max_stack
                    || s.hive_payload.is_some()
                    || s.shulker_box.is_some()
                    || s.fish_bucket_health.is_some()
                {
                    return Err(ERRO);
                }
                m.carga.push(s)
            }
        }
        w.fauna = a;
    }
    Ok(jogo)
}
