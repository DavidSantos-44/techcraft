//! Envelope experimental de coorte; NÃO acrescenta versão ao DVXL.
//! Registra a coorte admitida como uma identidade imutável, nunca uma
//! promessa de que o próximo tile foi preparado. O SPR1 real fica intacto.
use super::*;
use crate::updater::sha256_hex;
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
use crate::spring_profile_fixture::{ProfileIdentity,EnvelopeError,encode,decode};

#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
const TAG:&[u8;4]=b"SPR2";
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
const RECIPE:&[u8;40]=&crate::spring_runtime::PROVIDER_RECIPE;
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
const HEADER:usize=142;
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
const MAX_INNER:usize=32*1024*1024+1024;
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
const DIGEST:usize=64;

#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) struct Descriptor {center:ChunkPos,neighbor:ChunkPos,checks:u8,initial:u32,adjacent:u32,footprint:String}
#[derive(Debug,PartialEq,Eq)]
pub(super) enum CohortError {Legacy,Tag,Version,Recipe,Descriptor,Identity,Truncated,TooLarge,Checksum,#[cfg(any(test,feature="qa-spring-runtime-persistence"))] Inner(EnvelopeError),Admission,ProofMismatch}

impl Descriptor {
    pub(super) fn neighbor(&self)->ChunkPos{self.neighbor}
    pub(super) fn center(&self)->ChunkPos{self.center}
    pub(super) fn qa_wrong_footprint(&self)->Self{
        let mut copy=self.clone();
        copy.footprint.replace_range(0..1,if &copy.footprint[..1]=="0"{"1"}else{"0"});
        copy
    }
    fn valid(&self)->bool {
        let x=self.center.x.abs_diff(self.neighbor.x);let z=self.center.z.abs_diff(self.neighbor.z);
        [self.center.x,self.center.z,self.neighbor.x,self.neighbor.z].iter().all(|c|c.unsigned_abs()<=1_874_900)
            && matches!((x,z),(5,0)|(0,5))&&self.checks==10
            && (1..=384).contains(&self.initial)&&(1..=384).contains(&self.adjacent)
            && self.footprint.len()==64&&self.footprint.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))
    }
    /// Só Ready comprovado gera identidade. O hash inclui estado natural,
    /// estado proposto e posição, com ordenação canônica sem mapa aleatório.
    pub(super) fn from_provider(provider:&Provider)->Result<Self,CohortError>{
        let Some((neighbor,Ok(10)))=provider.attempted else{return Err(CohortError::Admission);};
        if provider.ready.len()!=50{return Err(CohortError::Admission);}
        let mut cells=Vec::new();let mut initial=0;let mut adjacent=0;
        for (pos,c) in &provider.ready {
            let natural=generate_chunk(provider.seed,*pos);let (ox,oz)=pos.origin();let n=CHUNK_SIZE as usize;
            let owner=if provider.center.chebyshev(*pos)<=2{provider.center}
                else if neighbor.chebyshev(*pos)<=2{neighbor}else{return Err(CohortError::Descriptor);};
            for (i,(&b,&a)) in natural.blocks().iter().zip(c.blocks()).enumerate(){
                if a==b {continue;}
                if !is_water(a)||owner.chebyshev(*pos)>=2{return Err(CohortError::Descriptor);}
                let p=IVec3::new(ox+(i%n)as i32,(i/(n*n))as i32,oz+(i/n%n)as i32);
                cells.push((p.x,p.y,p.z,b.0,a.0));
                if owner==provider.center {initial+=1;}else{adjacent+=1;}
            }
        }
        if initial as usize!=provider.initial.writes.len(){return Err(CohortError::ProofMismatch);}
        cells.sort_unstable();let mut bytes=Vec::new();
        for (x,y,z,b,a) in cells {
            bytes.extend_from_slice(&x.to_le_bytes());bytes.extend_from_slice(&y.to_le_bytes());bytes.extend_from_slice(&z.to_le_bytes());
            bytes.extend_from_slice(&b.to_le_bytes());bytes.extend_from_slice(&a.to_le_bytes());
        }
        let d=Self{center:provider.center,neighbor,checks:10,initial,adjacent,footprint:sha256_hex(&bytes)};
        if !d.valid(){return Err(CohortError::Descriptor);}Ok(d)
    }
}

#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
fn check_anchor(profile:ProfileIdentity,d:&Descriptor)->Result<(),CohortError>{
    if profile.world_id==0{return Err(CohortError::Identity);}
    if !d.valid(){return Err(CohortError::Descriptor);}
    let spawn=find_dry_spawn(profile.seed).ok_or(CohortError::Descriptor)?;
    if ChunkPos::from_world(spawn.0,spawn.2)!=d.center{return Err(CohortError::Descriptor);}
    Ok(())
}

#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
pub(super) fn pack(profile:ProfileIdentity,d:&Descriptor,payload:&[u8])->Result<Vec<u8>,CohortError>{
    check_anchor(profile,d)?;
    let inner=encode(profile,payload).map_err(CohortError::Inner)?;
    let mut out=Vec::new();out.extend_from_slice(TAG);out.push(1);out.extend_from_slice(RECIPE);
    for v in [d.center.x,d.center.z,d.neighbor.x,d.neighbor.z]{out.extend_from_slice(&v.to_le_bytes());}
    out.push(d.checks);out.extend_from_slice(&d.initial.to_le_bytes());out.extend_from_slice(&d.adjacent.to_le_bytes());
    out.extend_from_slice(d.footprint.as_bytes());out.extend_from_slice(&(inner.len()as u64).to_le_bytes());
    assert_eq!(out.len(),HEADER);out.extend_from_slice(&inner);
    let hash=sha256_hex(&out);out.extend_from_slice(hash.as_bytes());Ok(out)
}

#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
pub(super) fn unpack(bytes:&[u8],expected:ProfileIdentity)->Result<(Descriptor,&[u8]),CohortError>{
    if bytes.starts_with(b"SPR1")||bytes.starts_with(b"DVXL"){return Err(CohortError::Legacy);}
    if bytes.len()<HEADER+DIGEST{return Err(CohortError::Truncated);}
    if &bytes[..4]!=TAG{return Err(CohortError::Tag);}
    if bytes[4]!=1{return Err(CohortError::Version);}
    if &bytes[5..45]!=RECIPE{return Err(CohortError::Recipe);}
    let i32_at=|i|i32::from_le_bytes(bytes[i..i+4].try_into().unwrap());
    let u32_at=|i|u32::from_le_bytes(bytes[i..i+4].try_into().unwrap());
    let descriptor=Descriptor{center:ChunkPos::new(i32_at(45),i32_at(49)),neighbor:ChunkPos::new(i32_at(53),i32_at(57)),
        checks:bytes[61],initial:u32_at(62),adjacent:u32_at(66),footprint:std::str::from_utf8(&bytes[70..134]).map_err(|_|CohortError::Descriptor)?.into()};
    // Nenhuma geração cara antes de verificar tamanho e integridade.
    let n=usize::try_from(u64::from_le_bytes(bytes[134..142].try_into().unwrap())).map_err(|_|CohortError::TooLarge)?;
    if n>MAX_INNER{return Err(CohortError::TooLarge);}
    if bytes.len()!=HEADER+n+DIGEST{return Err(CohortError::Truncated);}
    let (body,digest)=bytes.split_at(HEADER+n);
    if digest!=sha256_hex(body).as_bytes(){return Err(CohortError::Checksum);}
    if !descriptor.valid(){return Err(CohortError::Descriptor);}
    let inner=decode(&body[HEADER..],expected).map_err(CohortError::Inner)?;
    check_anchor(expected,&descriptor)?;
    Ok((descriptor,inner))
}

#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
pub(super) fn require_same(provider:&Provider,d:&Descriptor)->Result<(),CohortError>{
    if Descriptor::from_provider(provider)?!=*d{return Err(CohortError::ProofMismatch);}
    Ok(())
}

#[cfg(test)]
fn rehydrate(profile:ProfileIdentity,epoch:u64,d:&Descriptor)->Result<Provider,CohortError>{
    check_anchor(profile,d)?;
    let initial=prepare_new_world(profile.seed).map_err(|_|CohortError::Admission)?;
    let mut provider=Provider::from_pilot(profile.world_id,epoch,initial).ok_or(CohortError::Admission)?;
    if provider.try_neighbor(d.neighbor)!=Some(Ok(10)){return Err(CohortError::Admission);}
    require_same(&provider,d)?;Ok(provider)
}

#[test]
#[ignore="envelope regional de teste, recomputação integral e save antes da chegada"]
fn coorte_perfil_persistivel_reabre_sem_inventar_tile_ou_fonte() {
    let profile=ProfileIdentity{world_id:42,seed:0};
    let mut provider=Provider::from_pilot(profile.world_id,1,prepare_new_world(0).unwrap()).unwrap();
    let east=provider.center.offset(5,0);assert_eq!(provider.try_neighbor(east),Some(Ok(10)));
    let d=Descriptor::from_provider(&provider).unwrap();assert_eq!((d.initial,d.adjacent),(93,62));
    let mut w=World::new(profile.seed);
    for c in provider.initial.initial_chunks(){w.insert_chunk(c.clone());}
    // Save ANTES de chegar ao novo tile. As fontes iniciais são retiradas
    // pelo jogador; o provider ainda guarda a receita original imutável.
    let removed:Vec<_>=provider.initial.written_blocks().iter().filter_map(|&(x,y,z,b,a)|
        (matches!(b,STONE|DEEPSLATE)&&a==WATER).then_some(IVec3::new(x,y,z))).collect();
    assert_eq!(removed.len(),2);
    let mut fluid=FluidSystem::new();for &p in &removed {w.set_block(p,AIR);fluid.notify(p);}
    for _ in 0..10{fluid.tick(&mut w,0.05);fluid.process_light(&mut w,Some(provider.center));}
    let payload=world_to_bytes(&w);let wrapped=pack(profile,&d,&payload).unwrap();let (metadata,inner)=unpack(&wrapped,profile).unwrap();
    assert_eq!(metadata,d);assert_eq!(inner,payload);
    let spr1=encode(profile,&payload).unwrap();assert_eq!(unpack(&spr1,profile),Err(CohortError::Legacy));assert_eq!(decode(&spr1,profile).unwrap(),payload);
    assert_eq!(unpack(&payload,profile),Err(CohortError::Legacy));
    assert_eq!(unpack(&wrapped,ProfileIdentity{world_id:43,..profile}),Err(CohortError::Inner(EnvelopeError::WrongIdentity)));
    assert_eq!(unpack(&wrapped,ProfileIdentity{seed:1,..profile}),Err(CohortError::Inner(EnvelopeError::WrongIdentity)));
    let redigest=|v:&mut Vec<u8>|{v.truncate(v.len()-DIGEST);let hash=sha256_hex(v);v.extend_from_slice(hash.as_bytes());};
    let mut bad=wrapped.clone();bad[4]=2;redigest(&mut bad);assert_eq!(unpack(&bad,profile),Err(CohortError::Version));
    let mut bad=wrapped.clone();bad[5]^=1;redigest(&mut bad);assert_eq!(unpack(&bad,profile),Err(CohortError::Recipe));
    let mut bad=wrapped.clone();bad[61]=9;redigest(&mut bad);assert_eq!(unpack(&bad,profile),Err(CohortError::Descriptor));
    let mut bad=wrapped.clone();bad[53..57].copy_from_slice(&d.center.x.to_le_bytes());redigest(&mut bad);assert_eq!(unpack(&bad,profile),Err(CohortError::Descriptor));
    let mut bad=wrapped.clone();
    bad[45..49].copy_from_slice(&(d.center.x+5).to_le_bytes());bad[53..57].copy_from_slice(&(d.neighbor.x+5).to_le_bytes());
    redigest(&mut bad);assert_eq!(unpack(&bad,profile),Err(CohortError::Descriptor),"coorte axial deslocada não equivale ao spawn");
    let mut bad=wrapped.clone();bad[134..142].copy_from_slice(&((MAX_INNER as u64)+1).to_le_bytes());redigest(&mut bad);assert_eq!(unpack(&bad,profile),Err(CohortError::TooLarge));
    let mut bad=wrapped.clone();bad[HEADER]^=1;assert_eq!(unpack(&bad,profile),Err(CohortError::Checksum));
    let mut bad=wrapped.clone();bad[HEADER+82]^=1;redigest(&mut bad);
    assert_eq!(unpack(&bad,profile),Err(CohortError::Inner(EnvelopeError::Checksum)),"digest externo não mascara corrupção SPR1");
    assert_eq!(unpack(&wrapped[..wrapped.len()-1],profile),Err(CohortError::Truncated));

    let original_save=wrapped.clone();
    let fresh=rehydrate(profile,2,&metadata).unwrap();assert_eq!(Descriptor::from_provider(&fresh).unwrap(),d);
    let mut bad=d.clone();bad.footprint.replace_range(0..1,if &bad.footprint[..1]=="0"{"1"}else{"0"});
    assert_eq!(require_same(&fresh,&bad),Err(CohortError::ProofMismatch));
    let mut restored=world_from_bytes(inner).unwrap();let mut fluid=FluidSystem::new();
    let stale=provider.get(provider.request(provider.center)).unwrap();
    assert!(!fresh.publish(&mut restored,fresh.request(fresh.center),stale));
    let mut blocked=0;let mut arrived=0;
    let mut order:Vec<_>=fresh.ready.keys().copied().collect();order.sort_unstable();order.reverse();
    for p in order{
        let pending=fresh.request(p);
        if restored.contains_chunk(p) {
            assert!(!fresh.publish(&mut restored,pending,fresh.get(pending).unwrap()));blocked+=1;
            fluid.notify_reopened_chunk_interior(&restored,p);
        }else{
            assert!(fresh.publish(&mut restored,pending,fresh.get(pending).unwrap()));arrived+=1;
        }
        fluid.notify_primed_chunk_border(&restored,p);
    }
    assert_eq!(restored.chunk_count(),50);assert_eq!((blocked,arrived),(3,47));
    assert!(fresh.get(fresh.request(east.offset(5,0))).is_none());
    let mut ticks=0;
    for _ in 0..1200{ticks+=1;fluid.tick(&mut restored,0.05);fluid.process_light(&mut restored,Some(fresh.center));if fluid.spring_probe_quiescent()&&fluid.light_backlog()==0{break;}}
    assert!(fluid.spring_probe_quiescent()&&fluid.light_backlog()==0);
    for &p in &removed {assert!(!is_water(restored.get_block(p)));}
    let second=pack(profile,&d,&world_to_bytes(&restored)).unwrap();let (d2,b2)=unpack(&second,profile).unwrap();assert_eq!(d2,d);
    let final_world=world_from_bytes(b2).unwrap();for &p in &removed{assert!(!is_water(final_world.get_block(p)));}
    assert_eq!(wrapped,original_save);
    println!("SPRING_COHORT_PROFILE_OK seed=0 region_writes=93,62 edited_wins={blocked} arrived={arrived} stale=1 removed=2 drain_ticks={ticks} wrong=2 invalid=9 footprint_mismatch=1 legacy=2 unknown=1 reopens=2");
}
