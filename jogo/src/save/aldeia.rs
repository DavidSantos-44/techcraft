//! A camada interna guarda os dados profissionais. Só os ids infectados
//! precisam de uma marca extra, aplicada depois da leitura da vila.
use super::*;
use crate::{aldeia_zumbi::*, dye_palette::DyeColor};
pub(super) const VERSAO: u32 = u32::from_le_bytes(*b"ALZ1");
fn pos(b: &mut Vec<u8>, p: Vec3) {
    for f in [p.x, p.y, p.z] {
        b.extend(f.to_le_bytes())
    }
}
pub(super) fn gravar(
    mut b: Vec<u8>,
    w: &World,
    e: &SaveExtras,
    outros: &[(&World, &SaveExtras)],
) -> Vec<u8> {
    let Some((w, e)) = std::iter::once((w, e))
        .chain(outros.iter().copied())
        .find(|(w, _)| w.dimension == Dimension::Overworld)
    else {
        return b;
    };
    let a = &w.aldeia;
    let mut ids: Vec<_> = e
        .village
        .iter()
        .flat_map(|v| v.mobs)
        .filter(|m| infectado(m) && m.health > 0.)
        .map(|m| m.id)
        .collect();
    if ids.is_empty() && a == &Estado::default() {
        return b;
    }
    ids.sort_unstable();
    b.truncate(b.len() - 4);
    let inicio = b.len();
    b.extend((ids.len() as u32).to_le_bytes());
    for id in ids {
        b.extend(id.to_le_bytes())
    }
    b.extend(a.espera.to_le_bytes());
    b.extend(a.rodada.to_le_bytes());
    b.push(a.visita.is_some() as u8);
    if let Some(v) = &a.visita {
        pos(&mut b, v.pos);
        b.extend(v.restante.to_le_bytes());
        b.extend([v.invisivel as u8, v.indice, v.cor as u8]);
        b.extend(v.usos);
        b.extend(v.gole.to_le_bytes())
    }
    b.extend([a.lider.map_or(255, |i| i as u8), a.lhamas.len() as u8]);
    for l in &a.lhamas {
        pos(&mut b, l.pos);
        b.extend(l.vida.to_le_bytes());
        b.extend(l.yaw.to_le_bytes());
        b.extend([
            l.forca,
            l.domada as u8,
            l.bau as u8,
            l.cor.map_or(255, |c| c as u8),
            l.carga.len() as u8,
        ]);
        for s in &l.carga {
            write_slot(&mut b, Some(*s))
        }
    }
    if a.lhamas.iter().any(|l|l.red_carpet_paid.is_some()){
        b.extend_from_slice(b"CAR1");
        for l in &a.lhamas{b.push(match l.red_carpet_paid{None=>0,Some(true)=>1,Some(false)=>2});}
    }
    #[cfg(feature="qa-llama-player-lead")]
    if a.has_paid_leads(){
        b.extend_from_slice(b"LPL1");
        for l in &a.lhamas{b.push(l.paid_player_lead as u8);}
    }
    b.extend(((b.len() - inicio) as u32).to_le_bytes());
    b.extend_from_within(4..8);
    b[4..8].copy_from_slice(&VERSAO.to_le_bytes());
    b.extend(crc32(&b).to_le_bytes());
    b
}
const ERRO: SaveError = SaveError::CorruptChunk;
fn cor(c: u8) -> Result<DyeColor, SaveError> {
    DyeColor::ALL.get(c as usize).copied().ok_or(ERRO)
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
pub(super) fn ler(b: &[u8]) -> Result<SaveGame, SaveError> {
    if b.len() < 24 || crc32(&b[..b.len() - 4]).to_le_bytes() != b[b.len() - 4..] {
        return Err(ERRO);
    }
    let fim = b.len() - 12;
    let tam = u32::from_le_bytes(b[fim..fim + 4].try_into().unwrap()) as usize;
    let n = fim.checked_sub(tam).filter(|&n| n >= 8).ok_or(ERRO)?;
    let anterior = u32::from_le_bytes(b[fim + 4..fim + 8].try_into().unwrap());
    if anterior == VERSAO || !supported_disk_version(anterior) {
        return Err(ERRO);
    }
    let mut base = b[..n].to_vec();
    base[4..8].copy_from_slice(&anterior.to_le_bytes());
    base.extend(crc32(&base).to_le_bytes());
    let mut jogo = game_from_bytes(&base)?;
    let (w, mobs) = std::iter::once((&mut jogo.world, &mut jogo.village_mobs))
        .chain(
            jogo.others
                .iter_mut()
                .map(|o| (&mut o.world, &mut o.village_mobs)),
        )
        .find(|(w, _)| w.dimension == Dimension::Overworld)
        .ok_or(ERRO)?;
    let mut r = Reader {
        data: &b[n..fim],
        at: 0,
    };
    let mut mapa: HashMap<_, _> = mobs
        .iter_mut()
        .filter(|m| m.kind == MobKind::Villager)
        .map(|m| (m.id, m))
        .collect();
    for _ in 0..r.u32()? {
        infectar(mapa.remove(&r.u64()?).ok_or(ERRO)?);
    }
    let a = &mut w.aldeia;
    a.espera = r.f32()?;
    a.rodada = r.u32()?;
    if !(0.0..=1.).contains(&a.espera) {
        return Err(ERRO);
    }
    if flag(&mut r)? {
        let v = Comerciante {
            pos: ponto(&mut r)?,
            restante: r.f32()?,
            invisivel: flag(&mut r)?,
            indice: r.u8()?,
            cor: cor(r.u8()?)?,
            usos: r.take(4)?.try_into().unwrap(),
            gole: r.f32()?,
        };
        if !(0.0..=1.2).contains(&v.gole)
            || !(0.0..=3.).contains(&v.restante)
            || v.indice >= 4
            || v.usos.iter().zip(v.ofertas()).any(|(&n, o)| n > o.max_uses)
        {
            return Err(ERRO);
        }
        a.visita = Some(v)
    }
    let k = r.u8()?;
    let total = r.u8()? as usize;
    if total > MAX {
        return Err(ERRO);
    }
    let reg = crate::item::ItemRegistry::new();
    for _ in 0..total {
        let mut l = Lhama::nova(ponto(&mut r)?, 1);
        l.vida = r.f32()?;
        l.yaw = r.f32()?;
        l.forca = r.u8()?;
        l.domada = flag(&mut r)?;
        l.bau = flag(&mut r)?;
        let c = r.u8()?;
        if c != 255 {
            l.cor = Some(cor(c)?)
        }
        let qtd = r.u8()? as usize;
        if !l.yaw.is_finite()
            || !(0.0..=22.).contains(&l.vida)
            || !(1..=5).contains(&l.forca)
            || qtd > l.capacidade()
            || (!l.domada && (l.cor.is_some() || l.bau))
        {
            return Err(ERRO);
        }
        for _ in 0..qtd {
            let s = r.slot(5)?.ok_or(ERRO)?;
            if !alz1_cargo_stack(s,&reg) {
                return Err(ERRO);
            }
            l.carga.push(s)
        }
        a.lhamas.push(l)
    }
    if k != 255 {
        if !a.lhamas.get(k as usize).is_some_and(|l| l.domada) {
            return Err(ERRO);
        }
        a.lider = Some(k as usize)
    }
    if r.data.get(r.at..r.at+4)==Some(b"CAR1".as_slice()){
        r.take(4)?;
        let mut any=false;
        for l in &mut a.lhamas{
            l.red_carpet_paid=match r.u8()?{0=>None,1=>Some(true),2=>Some(false),_=>return Err(ERRO)};
            if l.red_carpet_paid.is_some(){
                if !l.domada||l.cor!=Some(DyeColor::Red){return Err(ERRO);}
                any=true;
            }
        }
        if !any{return Err(ERRO);} // canonical: absent claims use legacy bytes
    }
    #[cfg(feature="qa-llama-player-lead")]
    if r.data.get(r.at..r.at+4)==Some(b"LPL1".as_slice()){
        r.take(4)?;
        if a.lider.is_some(){return Err(ERRO);}
        let mut any=false;
        for l in &mut a.lhamas{
            l.paid_player_lead=flag(&mut r)?;
            if l.paid_player_lead{
                if !l.domada||l.vida<=0.{return Err(ERRO);}
                any=true;
            }
        }
        if !any{return Err(ERRO);}
    }
    if r.at != r.data.len() {
        return Err(ERRO);
    }
    Ok(jogo)
}

#[cfg(test)]
#[test]
fn g38_carpet_car1_rejects_invalid_claims(){
    let mut world=World::new(993);
    let mut llama=Lhama::nova(Vec3::new(8.5,150.,8.5),2);
    llama.domada=true;llama.cor=Some(DyeColor::Red);llama.red_carpet_paid=Some(true);
    world.aldeia.lhamas.push(llama);
    let bytes=game_to_bytes(&world,None,&HashMap::new());
    let mark=bytes.windows(4).position(|b|b==b"CAR1").unwrap();
    assert_eq!(bytes[mark+4],1);
    assert_eq!(game_from_bytes(&bytes).unwrap().world.aldeia,world.aldeia);
    for invalid in [0,3,255]{
        let mut bad=bytes.clone();bad[mark+4]=invalid;
        let n=bad.len()-4;let crc=crc32(&bad[..n]);bad[n..].copy_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&bad).is_err());
    }
    world.aldeia.lhamas[0].cor=Some(DyeColor::Blue);
    let invalid=game_to_bytes(&world,None,&HashMap::new());
    assert!(game_from_bytes(&invalid).is_err());
    println!("G38_CARPET_CODEC_OK paid_roundtrip=1 crc_valid_invalid=4");
}

#[cfg(all(test,feature="qa-llama-player-lead"))]
#[test]
fn g42_paid_llama_lead_alz1_codec(){
    let mut w=World::new(993);
    let mut l=Lhama::nova(Vec3::new(8.5,150.,8.5),2);
    l.domada=true;l.cor=Some(DyeColor::Red);l.red_carpet_paid=Some(true);
    w.aldeia.lhamas.push(l);
    let old=game_to_bytes(&w,None,&HashMap::new());
    assert!(!old.windows(4).any(|b|b==b"LPL1"));
    w.aldeia.lhamas[0].paid_player_lead=true;
    let bytes=game_to_bytes(&w,None,&HashMap::new());
    let mark=bytes.windows(4).position(|b|b==b"LPL1").unwrap();
    assert!(bytes[..mark].windows(4).any(|b|b==b"CAR1"));
    assert_eq!(bytes[mark+4],1);
    assert_eq!(game_from_bytes(&bytes).unwrap().world.aldeia,w.aldeia);
    for value in [0,2,255]{
        let mut bad=bytes.clone();bad[mark+4]=value;let n=bad.len()-4;
        let crc=crc32(&bad[..n]);bad[n..].copy_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&bad).is_err());
    }
    w.aldeia.lider=Some(0);assert!(game_from_bytes(&game_to_bytes(&w,None,&HashMap::new())).is_err());
    w.aldeia.lider=None;w.aldeia.lhamas[0].vida=0.;
    assert!(game_from_bytes(&game_to_bytes(&w,None,&HashMap::new())).is_err());
    w.aldeia.lhamas[0].vida=22.;w.aldeia.lhamas[0].paid_player_lead=false;
    assert_eq!(game_to_bytes(&w,None,&HashMap::new()),old);
    println!("G42_LLAMA_LEAD_CODEC_OK legacy_exact=1 carpet_coexists=1 invalid_claims=5");
}

#[cfg(all(test,not(feature="qa-llama-player-lead")))]
#[test]
fn g42_paid_llama_lead_feature_off_refuses_suffix(){
    let mut w=World::new(993);
    let mut l=Lhama::nova(Vec3::new(8.5,150.,8.5),2);l.domada=true;
    w.aldeia.lhamas.push(l);
    let old=game_to_bytes(&w,None,&HashMap::new());
    assert_eq!(game_from_bytes(&old).unwrap().world.aldeia,w.aldeia);
    // A structurally valid ALZ1 with a canonical paid-claim suffix
    // must never silently discard the item in a feature-off reader.
    let mut bytes=old.clone();let footer=bytes.len()-12;
    let size=u32::from_le_bytes(bytes[footer..footer+4].try_into().unwrap());
    bytes.splice(footer..footer,b"LPL1\x01".iter().copied());
    let footer=footer+5;bytes[footer..footer+4].copy_from_slice(&(size+5).to_le_bytes());
    let n=bytes.len()-4;let crc=crc32(&bytes[..n]);bytes[n..].copy_from_slice(&crc.to_le_bytes());
    assert!(game_from_bytes(&bytes).is_err());
    println!("G42_LLAMA_LEAD_FEATURE_OFF_OK legacy=1 paid_suffix_refused=1");
}

#[test]
fn g42_llama_cargo_codec(){
    use crate::item::{ITEM_IRON_BOOTS,ITEM_STONE};
    let mut world=World::new(993);let reg=ItemRegistry::new();
    let mut l=Lhama::nova(Vec3::new(8.5,150.,8.5),2);l.domada=true;l.bau=true;
    let mut boots=ItemStack::new(&reg,ITEM_IRON_BOOTS,1);
    boots.durability=Some(17);boots.name=ItemName::new("Botas QA");
    boots.enchants.set(crate::enchant::Enchantment::Protection,2);
    l.carga.push(boots);world.aldeia.lhamas.push(l);
    let old=game_to_bytes(&world,None,&HashMap::new());
    let loaded=game_from_bytes(&old).unwrap();
    assert_eq!(loaded.world.aldeia,world.aldeia);
    assert_eq!(game_to_bytes(&loaded.world,None,&HashMap::new()),old);
    for bad in [ItemStack{count:65,..ItemStack::new(&reg,ITEM_STONE,1)},
        ItemStack{durability:Some(0),..boots},
        ItemStack::new(&reg,ItemId(4100),1)]{
        assert!(!alz1_cargo_stack(bad,&reg));
        world.aldeia.lhamas[0].carga[0]=bad;
        let bytes=game_to_bytes(&world,None,&HashMap::new());
        assert!(game_from_bytes(&bytes).is_err());
    }
    println!("G42_LLAMA_CARGO_CODEC_OK legacy_exact=1 malformed_refused=3");
}
