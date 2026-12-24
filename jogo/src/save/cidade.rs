//! Perfil experimental independente. Os blocos continuam no codec de chunks.
//! O rodapé guarda somente o estado ativo do Overworld e a versão interna.
//! Envelope CTS1 e o mais externo: CTS1 -> CAM1 (camaras QA) ->
//! v120 -> v119 -> v118 -> v116 -> v115 -> v114 -> resto/v113.
//! Sem qa-cidade-ancestral este modulo nem compila e o CTS1 e
//! recusado como versao nao suportada.
use super::*;
use crate::cidade_ancestral::{
    guardiao::{Guardiao, Interesse, VIDA},
    Estado, Pulso, GRITADOR, GRITO_LOCAL_TICKS, AVISOS_MAX, DECAIMENTO_AVISO, INTERVALO_AVISO,
};
pub(super) const VERSAO: u32 = u32::from_le_bytes(*b"CTS1");
// Extensão opcional exclusiva do perfil QA. CTS1 legado sem NAT1
// abre intacto, mas não prova origem de bloco de chunk já editado.
const ORIGEM:&[u8;4]=b"NAT1";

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
    let mut naturais:Vec<_>=w.chunks().filter(|c|c.edited).flat_map(|c| {
        let (ox,oz)=c.pos.origin();
        c.gritadores_naturais.iter().copied().map(move |i|
            IVec3::new(ox+(i%16) as i32,(i/256) as i32,oz+((i/16)%16) as i32))
    }).collect();
    naturais.sort_unstable_by_key(|p|(p.x,p.y,p.z));
    let mut locais:Vec<_>=e.gritos_locais.iter().copied().filter(|&(p,_)|
        w.get_block(p)==GRITADOR && !w.gritador_natural(p)
            && w.chunk(ChunkPos::from_world(p.x,p.z)).is_some_and(|c|c.edited)).collect();
    locais.sort_unstable_by_key(|(p,_)|(p.x,p.y,p.z));
    if !naturais.is_empty()||!locais.is_empty() {
        b.extend_from_slice(ORIGEM);b.extend((naturais.len() as u32).to_le_bytes());
        for p in naturais {for n in [p.x,p.y,p.z] {b.extend(n.to_le_bytes());}}
        b.push(locais.len() as u8);
        for (p,ticks) in locais {
            for n in [p.x,p.y,p.z] {b.extend(n.to_le_bytes());}
            b.push(ticks);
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
    fn posicao(&mut self)->Result<IVec3,SaveError>{
        let p=IVec3::new(i32::from_le_bytes(self.bytes()?),i32::from_le_bytes(self.bytes()?),i32::from_le_bytes(self.bytes()?));
        if !(0..crate::chunk::WORLD_HEIGHT).contains(&p.y)||p.x.unsigned_abs()>30000000||p.z.unsigned_abs()>30000000{
            return Err(SaveError::CorruptChunk);
        }
        Ok(p)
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
        avisos: l.byte(AVISOS_MAX)?,
        decaimento: l.curto(DECAIMENTO_AVISO)?,
        intervalo: l.curto(INTERVALO_AVISO)?,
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
    let mut naturais=Vec::new();
    if !l.0.is_empty(){
        if &l.bytes::<4>()?!=ORIGEM{return Err(SaveError::CorruptChunk);}
        let n=u32::from_le_bytes(l.bytes()?) as usize;
        if n>l.0.len()/12{return Err(SaveError::Truncated);}
        for _ in 0..n {
            let p=l.posicao()?;
            if naturais.last().is_some_and(|q:&IVec3|(q.x,q.y,q.z)>=(p.x,p.y,p.z))
                || e.gritadores_sem_invocacao.contains(&p){return Err(SaveError::CorruptChunk);}
            naturais.push(p);
        }
        for _ in 0..l.byte(64)?{
            let p=l.posicao()?;let ticks=l.byte(GRITO_LOCAL_TICKS)?;
            if ticks==0 || e.gritos_locais.last().is_some_and(|(q,_)|(q.x,q.y,q.z)>=(p.x,p.y,p.z)){
                return Err(SaveError::CorruptChunk);
            }
            e.gritos_locais.push((p,ticks));
        }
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
    // Reconstitui somente prova POSITIVA gravada. A geometria da planta
    // valida posições no leitor sem regerar o terreno editado (1 chunk
    // descartável por posição de chunk). O legado sem seção nunca
    // ganha autorização por coincidir com uma coordenada natural.
    naturais.sort_unstable_by_key(|p|(p.x.div_euclid(16),p.z.div_euclid(16),p.x,p.y,p.z));
    let mut esperado:Option<Chunk>=None;
    for p in naturais{
        let cp=ChunkPos::from_world(p.x,p.z);
        if esperado.as_ref().is_none_or(|c|c.pos!=cp){
            let mut c=Chunk::new(cp);crate::cidade_ancestral::ruinas::gerar(w.seed,&mut c);esperado=Some(c);
        }
        if !esperado.as_ref().unwrap().gritador_natural(p.x.rem_euclid(16),p.y,p.z.rem_euclid(16))
            || !w.restaurar_gritador_natural(p){return Err(SaveError::CorruptChunk);}
    }
    if e.gritos_locais.iter().any(|&(p,_)|w.get_block(p)!=GRITADOR||w.gritador_natural(p)){
        return Err(SaveError::CorruptChunk);
    }
    w.cidade = e;
    Ok(g)
}

#[cfg(test)]
mod origem_tests {
    use super::*;
    use crate::{block::AIR,cidade_ancestral::{self as ca,Retorno},generation::generate_chunk};

    fn fixture()->(World,IVec3,IVec3){
        let mut w=World::new(7);let c=ca::ruinas::centro(w.seed,0,0);let natural=c+IVec3::new(3,1,9);
        let colocado=natural+IVec3::new(1,0,0);
        w.insert_chunk(generate_chunk(w.seed,ChunkPos::from_world(natural.x,natural.z)));
        assert!(w.gritador_natural(natural));
        w.set_block(colocado,ca::GRITADOR);
        assert!(!w.gritador_natural(colocado));
        (w,natural,colocado)
    }
    fn inicio_e_origem(bytes:&[u8])->(usize,usize){
        assert_eq!(save_version_of(bytes),Some(VERSAO));
        let fim=bytes.len()-8;let n=u32::from_le_bytes(bytes[fim..fim+4].try_into().unwrap()) as usize;
        let inicio=fim-n;
        let tag=inicio+bytes[inicio..fim].windows(4).position(|p|p==ORIGEM).unwrap();
        (inicio,tag)
    }
    fn reescrever_cauda(bytes:&[u8],tail:&[u8])->Vec<u8>{
        let (inicio,tag)=inicio_e_origem(bytes);
        let mut out=bytes[..tag].to_vec();out.extend_from_slice(tail);
        out.extend(((out.len()-inicio) as u32).to_le_bytes());
        out.extend(crc32(&out).to_le_bytes());out
    }
    fn origem_tail(posicoes:&[IVec3],locais:&[(IVec3,u8)])->Vec<u8>{
        let mut tail=ORIGEM.to_vec();tail.extend((posicoes.len() as u32).to_le_bytes());
        for p in posicoes{for n in [p.x,p.y,p.z]{tail.extend(n.to_le_bytes());}}
        tail.push(locais.len() as u8);
        for (p,t) in locais {for n in [p.x,p.y,p.z]{tail.extend(n.to_le_bytes());}tail.push(*t);}
        tail
    }
    #[test]
    fn cidade_cts1_nat1_legado_nao_inventa_origem_e_recusa_registros(){
        let (mut w,natural,colocado)=fixture();
        let bytes=world_to_bytes(&w);
        let got=world_from_bytes(&bytes).unwrap();assert!(got.gritador_natural(natural));assert!(!got.gritador_natural(colocado));
        // Simula exatamente CTS1 anterior, sem NAT1. A posição
        // reconstruída coincide com a ruína mas o bloco editado é ambíguo.
        let legacy=reescrever_cauda(&bytes,&[]);
        let mut v=world_from_bytes(&legacy).unwrap();
        assert_eq!(v.get_block(natural),ca::GRITADOR);
        assert!(!v.gritador_natural(natural)&&!v.gritador_natural(colocado));
        let mut r=Retorno::default();ca::gritar(&mut v,natural,ca::meio(natural),&mut r);
        assert_eq!(r.grito,Some(natural));assert_eq!(v.cidade.avisos,0);
        // CRC válido não autoriza posição artificial/duplicada, timer
        // inválido, natural já removido, seção desconhecida ou truncada.
        for tail in [origem_tail(&[colocado],&[]),origem_tail(&[natural,natural],&[]),
            origem_tail(&[natural],&[(natural,1)]),origem_tail(&[natural],&[(colocado,0)]),
            b"BAD1".to_vec(),ORIGEM.to_vec()] {
            assert!(world_from_bytes(&reescrever_cauda(&bytes,&tail)).is_err());
        }
        w.set_block(natural,AIR);
        let sem_natural=world_to_bytes(&w);
        // Regravar marker removido não deve tornar-lo natural.
        // A mesma posição volta via set_block e continua não marcada.
        w.set_block(natural,ca::GRITADOR);assert!(!w.gritador_natural(natural));
        let atual=world_from_bytes(&world_to_bytes(&w)).unwrap();
        assert!(!atual.gritador_natural(natural));assert!(!atual.gritador_natural(colocado));
        assert_eq!(world_from_bytes(&sem_natural).unwrap().get_block(natural),AIR);
        println!("SCULK_CTS1_ORIGIN_OK legacy_fail_closed=1 corrupt6=1 removed=1 replacement=1");
    }
    fn passar(w:&mut World,n:u32){for _ in 0..n{ca::avancar(w,None,0.05);}}
    #[test]
    fn origem_positiva_natural_tres_avisos_save_quarto_e_recolocacao() {
        let (mut w,natural,posto)=fixture();
        // Colocação por ambos os caminhos reais de edição, DENTRO da
        // cidade original; posição natural só tem autorização da geração.
        let quieto=natural+IVec3::new(0,0,1);
        w.set_block_quiet(quieto,GRITADOR);
        assert!(!w.gritador_natural(posto)&&!w.gritador_natural(quieto));
        assert!(w.gritador_natural(natural));
        for n in 1..=3{
            let mut r=Retorno::default();ca::gritar(&mut w,natural,ca::meio(natural),&mut r);
            assert_eq!(w.cidade.avisos,n);assert!(!r.surgir);
            if n<3 {passar(&mut w,200);}
        }
        assert!(w.cidade.guardiao.is_none());
        // Alarme colocado pode gritar mesmo durante a recarga do rastreador,
        // sem reiniciar nenhum dos seus relógios.
        let contador=(w.cidade.avisos,w.cidade.intervalo,w.cidade.decaimento,w.cidade.trevas);
        for p in [posto,quieto]{
            let mut r=Retorno::default();ca::gritar(&mut w,p,ca::meio(p),&mut r);
            assert_eq!(r.grito,Some(p));assert!(!r.surgir);
        }
        assert_eq!((w.cidade.avisos,w.cidade.intervalo,w.cidade.decaimento,w.cidade.trevas),contador);
        passar(&mut w,37);
        assert_eq!((w.cidade.avisos,w.cidade.intervalo,w.cidade.decaimento,w.cidade.trevas),(3,163,11963,203));
        let mut w=world_from_bytes(&world_to_bytes(&w)).unwrap();
        assert_eq!((w.cidade.avisos,w.cidade.intervalo,w.cidade.decaimento,w.cidade.trevas),(3,163,11963,203));
        assert!(w.gritador_natural(natural));assert!(!w.gritador_natural(posto)&&!w.gritador_natural(quieto));
        let mut frio=Retorno::default();ca::gritar(&mut w,posto,ca::meio(posto),&mut frio);assert!(frio.grito.is_none());
        passar(&mut w,52);let mut cedo=Retorno::default();ca::gritar(&mut w,posto,ca::meio(posto),&mut cedo);
        assert!(cedo.grito.is_none());passar(&mut w,1);
        let mut pronto=Retorno::default();ca::gritar(&mut w,posto,ca::meio(posto),&mut pronto);assert_eq!(pronto.grito,Some(posto));
        assert_eq!(w.cidade.avisos,3);assert_eq!(w.cidade.intervalo,110);
        passar(&mut w,109);let mut cedo=Retorno::default();ca::gritar(&mut w,natural,ca::meio(natural),&mut cedo);
        assert!(cedo.grito.is_none());assert_eq!(w.cidade.avisos,3);
        passar(&mut w,1);
        let mut quarto=Retorno::default();ca::gritar(&mut w,natural,ca::meio(natural),&mut quarto);
        assert!(quarto.surgir);assert_eq!(w.cidade.avisos,4);
        assert!(w.cidade.guardiao.is_some());
        // Retirar e recolocar na mesma coordenada não recupera CAN_SUMMON.
        w.set_block(natural,AIR);w.set_block(natural,GRITADOR);
        assert!(!w.gritador_natural(natural));
        let mut w=world_from_bytes(&world_to_bytes(&w)).unwrap();
        assert!(!w.gritador_natural(natural));
        w.cidade.guardiao=None;passar(&mut w,200);
        let antes=(w.cidade.avisos,w.cidade.intervalo,w.cidade.decaimento,w.cidade.trevas);
        let mut r=Retorno::default();ca::gritar(&mut w,natural,ca::meio(natural),&mut r);
        assert_eq!(r.grito,Some(natural));assert!(!r.surgir);assert!(w.cidade.guardiao.is_none());
        assert_eq!((w.cidade.avisos,w.cidade.intervalo,w.cidade.decaimento,w.cidade.trevas),antes);
        println!("SCULK_ORIGIN_SAVE_OK natural=1 placed=2 warning3=1 fourth=1 local90=1 cooldown_reopened=163 reposed=1 reopens=2");
    }

}
