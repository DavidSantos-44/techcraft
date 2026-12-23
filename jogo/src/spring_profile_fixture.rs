//! Protótipo **somente de teste** de envelope de identidade do perfil.
//! Não é DVXL novo, não liga geração regional, não é caminho acessível
//! pelo menu. O conteúdo DVXL é o codec de verdade, intacto por dentro.
use crate::{chunk::{Chunk,ChunkPos}, dimension::Dimension, save::{world_to_bytes,world_from_bytes}, world::World, updater::sha256_hex};
use std::{fs::{self,OpenOptions},io::Write,path::{Path,PathBuf}};

const TAG:&[u8;4]=b"SPR1";
const FORMAT:u8=1;
const PROFILE:u8=1;
const BASE:&[u8;40]=&crate::spring_runtime::PROVIDER_RECIPE;
const SOLVER:u32=1;
const HEADER:usize=4+1+1+40+4+16+8+8;
const DIGEST:usize=64;
const MAX_PAYLOAD:usize=32*1024*1024; // limite desta bancada, não do jogo

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct ProfileIdentity {pub(crate) world_id:u128,pub(crate) seed:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum EnvelopeError {BadTag,UnknownVersion,UnknownProfile,UnknownRecipe,WrongIdentity,WrongWorld,Truncated,TooLarge,Checksum,Dvxl,Path,Io,Pending,Legacy}

impl ProfileIdentity {
    fn valid(self)->bool {self.world_id!=0}
}
pub(crate) fn encode(profile:ProfileIdentity,payload:&[u8])->Result<Vec<u8>,EnvelopeError> {
    if !profile.valid(){return Err(EnvelopeError::WrongIdentity);}
    if payload.len()>MAX_PAYLOAD{return Err(EnvelopeError::TooLarge);}
    let world=world_from_bytes(payload).map_err(|_|EnvelopeError::Dvxl)?;
    if world.seed!=profile.seed || world.dimension!=Dimension::Overworld{return Err(EnvelopeError::WrongWorld);}
    let mut out=Vec::with_capacity(HEADER+payload.len()+DIGEST);
    out.extend_from_slice(TAG);out.push(FORMAT);out.push(PROFILE);out.extend_from_slice(BASE);
    out.extend_from_slice(&SOLVER.to_le_bytes());out.extend_from_slice(&profile.world_id.to_le_bytes());out.extend_from_slice(&profile.seed.to_le_bytes());out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    assert_eq!(out.len(),HEADER);out.extend_from_slice(payload);
    out.extend_from_slice(sha256_hex(&out).as_bytes());Ok(out)
}
pub(crate) fn decode(bytes:&[u8],expected:ProfileIdentity)->Result<&[u8],EnvelopeError> {
    if bytes.starts_with(b"DVXL") {return Err(EnvelopeError::Legacy);}
    if bytes.len()<HEADER+DIGEST{return Err(EnvelopeError::Truncated);}
    if &bytes[..4]!=TAG{return Err(EnvelopeError::BadTag);}
    if bytes[4]!=FORMAT{return Err(EnvelopeError::UnknownVersion);}
    if bytes[5]!=PROFILE{return Err(EnvelopeError::UnknownProfile);}
    if &bytes[6..46]!=BASE || u32::from_le_bytes(bytes[46..50].try_into().unwrap())!=SOLVER{return Err(EnvelopeError::UnknownRecipe);}
    let got=ProfileIdentity{world_id:u128::from_le_bytes(bytes[50..66].try_into().unwrap()),seed:u64::from_le_bytes(bytes[66..74].try_into().unwrap())};
    if !got.valid() || got!=expected{return Err(EnvelopeError::WrongIdentity);}
    let n=usize::try_from(u64::from_le_bytes(bytes[74..82].try_into().unwrap())).map_err(|_|EnvelopeError::TooLarge)?;
    if n>MAX_PAYLOAD{return Err(EnvelopeError::TooLarge);}
    if bytes.len()!=HEADER+n+DIGEST{return Err(EnvelopeError::Truncated);}
    let (body,digest)=bytes.split_at(HEADER+n);
    if digest!=sha256_hex(body).as_bytes(){return Err(EnvelopeError::Checksum);}
    let payload=&body[HEADER..];
    let world=world_from_bytes(payload).map_err(|_|EnvelopeError::Dvxl)?;
    if world.seed!=got.seed || world.dimension!=Dimension::Overworld{return Err(EnvelopeError::WrongWorld);}
    Ok(payload)
}

/// Arquivo experimental isolado; o protótipo não toca no slot DVXL.
/// Preexistência de temporário é um estado de recuperação, não motivo
/// para substituir o arquivo antigo ou apagar bytes automaticamente.
struct FixtureSlot {path:PathBuf,tmp:PathBuf,profile:ProfileIdentity}
impl FixtureSlot {
    fn new(root:&Path,profile:ProfileIdentity)->Result<Self,EnvelopeError> {
        let canon=root.canonicalize().map_err(|_|EnvelopeError::Path)?;
        if canon.file_name().and_then(|s|s.to_str())!=Some("mundo-nascentes-perfil-piloto")
            || !root.symlink_metadata().is_ok_and(|m|m.is_dir() && !m.file_type().is_symlink()) {return Err(EnvelopeError::Path);}
        Ok(Self{path:canon.join("world.spr1"),tmp:canon.join("world.spr1.pending"),profile})
    }
    fn read(&self)->Result<Vec<u8>,EnvelopeError> {
        // Recusa link simbólico final; a bancada usa apenas um writer e
        // caminho canônico. Não afirmar segurança contra writer malicioso.
        if !self.path.symlink_metadata().is_ok_and(|m|m.is_file() && !m.file_type().is_symlink()) {return Err(EnvelopeError::Path);}
        let raw=fs::read(&self.path).map_err(|_|EnvelopeError::Io)?;
        Ok(decode(&raw,self.profile)?.to_vec())
    }
    fn stage(&self,payload:&[u8])->Result<(),EnvelopeError> {
        match self.path.symlink_metadata() {
            Ok(m) if !m.is_file() || m.file_type().is_symlink()=>return Err(EnvelopeError::Path),
            Ok(_)=>{self.read()?;}
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>(),
            Err(_)=>return Err(EnvelopeError::Io),
        }
        let bytes=encode(self.profile,payload)?;
        let mut fd=OpenOptions::new().write(true).create_new(true).open(&self.tmp).map_err(|e|
            if e.kind()==std::io::ErrorKind::AlreadyExists {EnvelopeError::Pending}else{EnvelopeError::Io})?;
        fd.write_all(&bytes).and_then(|_|fd.sync_all()).map_err(|_|EnvelopeError::Io)?;
        Ok(())
    }
    fn publish(&self)->Result<(),EnvelopeError> {
        if !self.tmp.symlink_metadata().is_ok_and(|m|m.is_file() && !m.file_type().is_symlink()) {return Err(EnvelopeError::Path);}
        let raw=fs::read(&self.tmp).map_err(|_|EnvelopeError::Io)?;decode(&raw,self.profile)?;
        if self.path.exists(){self.read()?;}
        // Um envelope único substitui perfil+payload de uma vez. Não
        // publicar dois arquivos separados que possam discordar no crash.
        // Bancada prova interrupção antes do rename; não simula perda de
        // energia do sistema de arquivos/flush de diretório no Windows.
        fs::rename(&self.tmp,&self.path).map_err(|_|EnvelopeError::Io)
    }
    fn save(&self,payload:&[u8])->Result<(),EnvelopeError>{self.stage(payload)?;self.publish()}
}

/// Chave volátil de publicação. A época não é identidade persistente;
/// dois mundos da mesma seed e mesmo chunk não aceitam resposta um do outro.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct ArrivalIdentity {profile:ProfileIdentity,dimension:Dimension,epoch:u64,pos:ChunkPos}
fn publish_chunk(world:&mut World,current:ArrivalIdentity,incoming:ArrivalIdentity,chunk:Chunk)->bool {
    current==incoming && current.pos==chunk.pos && current.profile.seed==world.seed
        && current.dimension==world.dimension && world.insert_generated_chunk(chunk)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{block::{AIR,is_water,STONE,DEEPSLATE,WATER}, fluid::FluidSystem, math::IVec3, spring_pilot::prepare_new_world};
    use std::time::{SystemTime,UNIX_EPOCH};
    struct Scratch(PathBuf);
    impl Scratch {fn new()->Self {let p=std::env::temp_dir().join(format!("tc-perfil-spring-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&p).unwrap();Self(p)}}
    impl Drop for Scratch {fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fn setup()->(Scratch,FixtureSlot,Vec<u8>) {
        let root=Scratch::new();let dir=root.0.join("mundo-nascentes-perfil-piloto");fs::create_dir_all(&dir).unwrap();
        let profile=ProfileIdentity{world_id:42,seed:0};let slot=FixtureSlot::new(&dir,profile).unwrap();
        let legacy=world_to_bytes(&World::new(99));fs::write(root.0.join("controle.dvxl"),&legacy).unwrap();
        (root,slot,legacy)
    }
    fn recompute_digest(bytes:&mut Vec<u8>) {let n=bytes.len()-DIGEST;bytes.truncate(n);let d=sha256_hex(bytes);bytes.extend_from_slice(d.as_bytes());}
    #[test]
    fn envelope_perfil_negativos_e_interrupcao_antes_da_publicacao() {
        let (root,slot,legacy)=setup();let profile=slot.profile;
        assert!(matches!(FixtureSlot::new(&root.0,profile),Err(EnvelopeError::Path)));
        let mut world=World::new(0);let first=world_to_bytes(&world);
        // Legacy fica legacy; tentativa experimental não o envolve nem
        // escreve seu conteúdo em outro perfil/gerador por conveniência.
        assert_eq!(decode(&legacy,profile),Err(EnvelopeError::Legacy));
        assert_eq!(encode(profile,&legacy),Err(EnvelopeError::WrongWorld));
        let other=ProfileIdentity{world_id:43,seed:0};
        slot.save(&first).unwrap();let original=fs::read(&slot.path).unwrap();
        assert_eq!(slot.read().unwrap(),first);
        assert_eq!(decode(&original,other),Err(EnvelopeError::WrongIdentity));
        assert_eq!(world_from_bytes(&original).err().is_some(),true);
        // Falhas com digest válido para testar estritamente os campos.
        for (index,expected) in [(4,EnvelopeError::UnknownVersion),(5,EnvelopeError::UnknownProfile),(6,EnvelopeError::UnknownRecipe),(46,EnvelopeError::UnknownRecipe),(50,EnvelopeError::WrongIdentity)] {
            let mut corrupt=original.clone();corrupt[index]^=0x40;recompute_digest(&mut corrupt);
            assert_eq!(decode(&corrupt,profile),Err(expected));
        }
        let mut corrupt=original.clone();corrupt[HEADER]^=1;assert_eq!(decode(&corrupt,profile),Err(EnvelopeError::Checksum));
        let mut corrupt=original.clone();corrupt[HEADER]^=1;recompute_digest(&mut corrupt);assert_eq!(decode(&corrupt,profile),Err(EnvelopeError::Dvxl));
        assert_eq!(decode(&original[..original.len()-1],profile),Err(EnvelopeError::Truncated));
        let mut too_large=original.clone();too_large[74..82].copy_from_slice(&(MAX_PAYLOAD as u64+1).to_le_bytes());recompute_digest(&mut too_large);
        assert_eq!(decode(&too_large,profile),Err(EnvelopeError::TooLarge));
        // Provar corte antes do rename: a cópia pendente, ainda que
        // válida, nunca é tomada como o último save automaticamente.
        world.set_block(IVec3::new(0,50,0),STONE);let second=world_to_bytes(&world);
        slot.stage(&second).unwrap();assert_eq!(slot.read().unwrap(),first);
        assert_eq!(slot.save(&second),Err(EnvelopeError::Pending));
        assert_eq!(fs::read(&slot.path).unwrap(),original);
        let restarted=FixtureSlot::new(slot.path.parent().unwrap(),profile).unwrap();assert_eq!(restarted.read().unwrap(),first);
        // Retomar explicitamente uma pendência válida no ambiente de teste.
        restarted.publish().unwrap();assert_eq!(restarted.read().unwrap(),second);assert!(!slot.tmp.exists());
        // Arquivo antigo não é substituído por tentativa errada/corrompida.
        let previous=fs::read(&slot.path).unwrap();let wrong=FixtureSlot::new(slot.path.parent().unwrap(),other).unwrap();
        assert_eq!(wrong.save(&second),Err(EnvelopeError::WrongIdentity));assert_eq!(fs::read(&slot.path).unwrap(),previous);
        slot.stage(&first).unwrap();let mut pending=fs::read(&slot.tmp).unwrap();pending[HEADER]^=1;fs::write(&slot.tmp,pending).unwrap();
        assert_eq!(slot.publish(),Err(EnvelopeError::Checksum));assert_eq!(slot.read().unwrap(),second);
        assert_eq!(fs::read(root.0.join("controle.dvxl")).unwrap(),legacy);
        println!("SPRING_PROFILE_ENVELOPE_OK unknown=5 corrupt=2 truncated=1 too_large=1 interrupted=1 pending=1 wrong_world=1 legacy_unchanged=1");
    }

    #[test]
    #[ignore="prova explícita do envelope experimental + codec real e drenagem"]
    fn perfil_nascente_reabre_edicao_precede_geracao_e_epoca() {
        let (root,slot,legacy)=setup();let profile=slot.profile;
        let first=prepare_new_world(0).expect("seed de referência");
        let sources:Vec<_>=first.written_blocks().iter().filter_map(|&(x,y,z,b,a)|(matches!(b,STONE|DEEPSLATE)&&a==WATER).then_some(IVec3::new(x,y,z))).collect();
        assert_eq!(sources.len(),2);
        let mut world=World::new(0);world.insert_chunks_batch(first.initial_chunks().to_vec());
        let edited:Vec<_>=world.chunks().filter(|c|c.edited).map(|c|c.pos).collect();assert_eq!(edited.len(),3);
        slot.save(&world_to_bytes(&world)).unwrap();
        let mut world=world_from_bytes(&slot.read().unwrap()).unwrap();
        for c in first.initial_chunks() {world.insert_generated_chunk(c.clone());}
        let center=ChunkPos::from_world(first.spawn().0,first.spawn().2);
        let mut fluid=FluidSystem::new();
        for &p in &sources {assert_eq!(world.get_block(p),WATER);world.set_block(p,AIR);fluid.notify(p);}
        for _ in 0..10 {fluid.tick(&mut world,0.05);fluid.process_light(&mut world,Some(center));}
        let before=edited.iter().map(|&p|(p,world.chunk(p).unwrap().blocks().to_vec())).collect::<Vec<_>>();
        slot.save(&world_to_bytes(&world)).unwrap();
        let mut restored=world_from_bytes(&slot.read().unwrap()).unwrap();
        for (p,ids) in &before {assert_eq!(restored.chunk(*p).unwrap().blocks(),ids);}
        // Novo worker recomputa a mesma proposta, mas não pode trocar
        // conteúdo de slots persistidos (mesmo seed/perfil). A identidade
        // e época impedem respostas de outro mundo ou carregamento.
        let generated=prepare_new_world(0).expect("recomputação determinística");
        assert_eq!(first.written_blocks(),generated.written_blocks());
        let mut fluid=FluidSystem::new();let mut blocked=0;let mut arrived=0;let mut stale=0;
        for c in generated.initial_chunks() {
            let current=ArrivalIdentity{profile,dimension:Dimension::Overworld,epoch:2,pos:c.pos};
            if restored.contains_chunk(c.pos) {
                assert!(!publish_chunk(&mut restored,current,current,c.clone()));blocked+=1;
                fluid.notify_reopened_chunk_interior(&restored,c.pos);
            } else {
                let other=ArrivalIdentity{profile:ProfileIdentity{world_id:43,seed:0},..current};
                let old=ArrivalIdentity{epoch:1,..current};
                assert!(!publish_chunk(&mut restored,current,other,c.clone()));stale+=1;
                assert!(!publish_chunk(&mut restored,current,old,c.clone()));stale+=1;
                assert!(publish_chunk(&mut restored,current,current,c.clone()));arrived+=1;
            }
            fluid.notify_primed_chunk_border(&restored,c.pos);
        }
        assert_eq!((blocked,arrived,stale),(3,22,44));
        for (p,ids) in &before {assert_eq!(restored.chunk(*p).unwrap().blocks(),ids);}
        let mut ticks=0;
        for _ in 0..1200 {ticks+=1;fluid.tick(&mut restored,0.05);fluid.process_light(&mut restored,Some(center));if fluid.spring_probe_quiescent()&&fluid.light_backlog()==0{break;}}
        assert!(fluid.spring_probe_quiescent()&&fluid.light_backlog()==0);
        for &p in &sources {assert!(!is_water(restored.get_block(p)),"fonte removida ressuscitou");}
        slot.save(&world_to_bytes(&restored)).unwrap();let final_world=world_from_bytes(&slot.read().unwrap()).unwrap();
        for &p in &sources {assert!(!is_water(final_world.get_block(p)));}
        assert_eq!(fs::read(root.0.join("controle.dvxl")).unwrap(),legacy);
        println!("SPRING_PROFILE_DRAIN_OK seed=0 sources_removed=2 edited_wins={blocked} arrived={arrived} stale_rejected={stale} reopens=3 drain_ticks={ticks} legacy_unchanged=1");
    }
}


#[test]
fn provider_geral22_spr1_recipe_rejects_old_bytes(){
    let profile=ProfileIdentity{world_id:42,seed:0};
    let payload=world_to_bytes(&World::new(0));
    let raw=encode(profile,&payload).unwrap();
    assert_eq!(decode(&raw,profile).unwrap(),payload);
    let mut previous=raw.clone();previous[6..46].copy_from_slice(b"eb7ec377b311c5f0084cee649a3bb7724ab0eeea");
    let body_len=previous.len()-DIGEST;previous.truncate(body_len);
    let digest=sha256_hex(&previous);previous.extend_from_slice(digest.as_bytes());
    assert_eq!(decode(&previous,profile),Err(EnvelopeError::UnknownRecipe));
    println!("SPRING_GERAL22_SPR1_RECIPE_OK previous_refused=1 digest_valid=1 current=1");
}
