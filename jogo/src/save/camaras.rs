//! Envelope exclusivo dos mundos experimentais. O perfil interno mantém
//! versão e checksum intactos. Inimigos transitórios voltam à fila no load.
use super::*;
use crate::camara_desafio::{plano, Ciclo, Estado, RECARGA, TRIAL_OMEN_I_TICKS};
pub(super) const VERSION: u32 = u32::from_le_bytes(*b"CAM1");
/// Only the private App feature recognizes discriminator 2. The original
/// flag reader accepts 0/1 and rejects new snapshots before room parsing.
#[cfg(feature="qa-omen-app")]
const OMEN_TAG:&[u8;4]=b"OMN1";
#[cfg(feature="qa-omen-app")]
const OMEN2_TAG:&[u8;4]=b"OMN2";
#[cfg(feature="qa-omen-app")]
pub(super) fn validate_live_omen(world:&World,others:&[(&World,&SaveExtras<'_>)])->Result<(),SaveError>{
    for w in std::iter::once(world).chain(others.iter().map(|o|o.0)){
        if let Some(record)=w.camaras.saved_omen{
            if w.camaras.pressagio||w.camaras.agouro!=0||w.cerco.pressagio!=0.||record.restore(w).is_none(){return Err(SaveError::CorruptChunk);}
        }
    }
    Ok(())
}
#[cfg(feature="qa-omen-app")]
fn write_omen(out:&mut Vec<u8>,record:crate::omen_qa::SavedOmen){
    use crate::omen_qa::Phase;
    let (kind,level,ticks,origin,center)=match record.phase{
        Phase::None=>(0,0,0,Vec3::ZERO,IVec3::new(0,0,0)),
        Phase::Bad{level,ticks}=>(1,level,ticks,Vec3::ZERO,IVec3::new(0,0,0)),
        Phase::Raid{level,ticks,origin,center}=>(2,level,u32::from(ticks),origin,center),
        Phase::Trial{level,ticks}=>(3,level,ticks,Vec3::ZERO,IVec3::new(0,0,0)),
    };
    let extended=record.remainder!=0||record.pending();
    out.extend(if extended{OMEN2_TAG}else{OMEN_TAG});out.extend([kind,level]);out.extend(ticks.to_le_bytes());
    for f in [origin.x,origin.y,origin.z]{out.extend(f.to_le_bytes());}
    for i in [center.x,center.y,center.z]{out.extend(i.to_le_bytes());}
    out.push(record.captain_claimed as u8);
    if extended{out.extend(record.remainder.to_le_bytes());}
}
pub(super) fn qa_stack(stack: ItemStack) -> bool {
    let id = stack.item.0;
    let qa_enchants = [
        crate::enchant::Enchantment::Densidade,
        crate::enchant::Enchantment::Ruptura,
        crate::enchant::Enchantment::Ventania,
    ];
    (1000..=1085).contains(&id)
        || (1100..=1105).contains(&id)
        || qa_enchants.into_iter().any(|e| stack.enchants.level(e) != 0)
}
// The external shulker archive is outside SaveExtras. A carrier may hide
// chamber items even if the slot itself looks ordinary; keep CAM1.
fn external_carrier(stack: ItemStack) -> bool {
    stack.shulker_box.is_some() || stack.item == crate::item::ITEM_SHULKER_BOX
}
fn external_blocks(w: &World) -> bool {
    w.chunks().any(|c| c.edited && c.blocks().contains(&crate::block::SHULKER_BOX_QA))
}
fn unresolved_live(w: &World, e: &SaveExtras, packed:bool) -> bool {
    !w.dispensers.orphaned.is_empty()
        || (!packed && (external_blocks(w)
        || e.tech.is_some_and(|t| t.kinetic.nodes.values().any(|n| {
            n.hopper_extra_qa.as_ref().is_some_and(|slots| slots.iter().any(Option::is_some))
        }))))
}
fn qa_blocks(w: &World) -> bool {
    w.chunks().any(|c| c.edited && c.blocks().iter().any(|b| (1000..=1133).contains(&b.0)))
}
pub(super) fn has_claims(g: &SaveGame) -> bool {
    std::iter::once(&g.world).chain(g.others.iter().map(|o| &o.world)).any(qa_blocks)
        || !fish_bucket_profile::loaded_claims(g, qa_stack).is_empty()
}
pub(super) fn wrap(base: Vec<u8>, world: &World, player: Option<&PlayerSave>, extras: &SaveExtras, others: &[(&World, &SaveExtras<'_>)], packed:bool) -> Vec<u8> {
    let Some(w) = std::iter::once(world)
        .chain(others.iter().map(|o| o.0))
        .find(|w| w.dimension == Dimension::Overworld)
    else {
        return base;
    };
    let e = &w.camaras;
    let claim:fn(ItemStack)->bool=if packed {qa_stack} else {|s|qa_stack(s)||external_carrier(s)};
    #[cfg(feature="qa-omen-app")]
    let no_omen=e.saved_omen.is_none();
    #[cfg(not(feature="qa-omen-app"))]
    let no_omen=true;
    if no_omen && !e.pressagio && e.agouro == 0 && e.salas.is_empty()
        && !std::iter::once(world).chain(others.iter().map(|o| o.0)).any(qa_blocks)
        && !std::iter::once((world, extras)).chain(others.iter().copied()).any(|(w,e)| unresolved_live(w,e,packed))
        && fish_bucket_profile::live_claims(player, world, extras, others, claim).is_empty()
    {
        return base;
    }
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend((base.len() as u64).to_le_bytes());
    out.extend(base);
    #[cfg(feature="qa-omen-app")]
    if let Some(saved)=e.saved_omen{
        out.push(2);out.extend(0u32.to_le_bytes());write_omen(&mut out,saved);
    }else{
        out.push(e.pressagio as u8);out.extend(e.agouro.to_le_bytes());
    }
    #[cfg(not(feature="qa-omen-app"))]
    {out.push(e.pressagio as u8);out.extend(e.agouro.to_le_bytes());}
    for (&(x, z), c) in &e.salas {
        out.extend(x.to_le_bytes());
        out.extend(z.to_le_bytes());
        out.extend(c.recarga_em(e.tick).to_le_bytes());
        out.extend((c.restantes + c.vivos).to_le_bytes());
        out.extend(c.pausa.to_le_bytes());
        out.push(c.sombrio as u8);
        out.push(c.participantes.len() as u8);
        for id in &c.participantes {
            out.extend(id.to_le_bytes())
        }
        out.extend((c.abertos.len() as u32).to_le_bytes());
        for &(escuro, id) in &c.abertos {
            out.push(escuro as u8);
            out.extend(id.to_le_bytes());
        }
    }
    out.extend(crc32(&out).to_le_bytes());
    out
}
fn take<'a>(b: &mut &'a [u8], n: usize) -> Result<&'a [u8], SaveError> {
    let (a, r) = b.split_at_checked(n).ok_or(SaveError::Truncated)?;
    *b = r;
    Ok(a)
}
fn flag(b: &mut &[u8]) -> Result<bool, SaveError> {
    match take(b, 1)?[0] {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(SaveError::CorruptChunk),
    }
}
pub(super) fn open(data: &[u8]) -> Result<SaveGame, SaveError> {
    if data.len() < 20 {
        return Err(SaveError::Truncated);
    }
    let (body, crc) = data.split_at(data.len() - 4);
    if crc32(body).to_le_bytes() != crc {
        return Err(SaveError::ChecksumMismatch);
    }
    let mut b = &body[8..];
    macro_rules! read {
        ($t:ty) => {
            <$t>::from_le_bytes(take(&mut b, std::mem::size_of::<$t>())?.try_into().unwrap())
        };
    }
    let n = usize::try_from(read!(u64)).map_err(|_| SaveError::CorruptChunk)?;
    let inner = take(&mut b, n)?;
    if save_version_of(inner) == Some(VERSION) {
        return Err(SaveError::CorruptChunk);
    }
    // CTS1 e sempre o mais externo; dentro do CAM1 e recusado.
    #[cfg(feature = "qa-cidade-ancestral")]
    if save_version_of(inner) == Some(super::cidade::VERSAO) {
        return Err(SaveError::CorruptChunk);
    }
    let mut g = game_from_bytes_sem_camaras(inner)?;
    let w = std::iter::once(&mut g.world)
        .chain(g.others.iter_mut().map(|o| &mut o.world))
        .find(|w| w.dimension == Dimension::Overworld)
        .ok_or(SaveError::CorruptChunk)?;
    let phase_tag=read!(u8);
    if phase_tag>1 && !(cfg!(feature="qa-omen-app")&&phase_tag==2){return Err(SaveError::CorruptChunk);}
    let mut e=Estado{pressagio:phase_tag==1,agouro:read!(u32),..Default::default()};
    #[cfg(feature="qa-omen-app")]
    if phase_tag==2{
        use crate::omen_qa::{Phase,SavedOmen};
        if e.agouro!=0||w.cerco.pressagio!=0.{return Err(SaveError::CorruptChunk);}
        let tag=take(&mut b,4)?;let extended=tag==OMEN2_TAG;
        if !extended&&tag!=OMEN_TAG{return Err(SaveError::CorruptChunk);}
        let (kind,level,ticks)=(read!(u8),read!(u8),read!(u32));
        let bits=[read!(u32),read!(u32),read!(u32)];
        let center=IVec3::new(read!(i32),read!(i32),read!(i32));
        let claimed=flag(&mut b)?;let remainder=if extended{read!(u32)}else{0};
        if kind!=2 && (bits!=[0;3]||center!=IVec3::new(0,0,0)){return Err(SaveError::CorruptChunk);}
        let phase=match kind{
            0 if level==0&&ticks==0=>Phase::None,
            1=>Phase::Bad{level,ticks},
            2=>Phase::Raid{level,ticks:u16::try_from(ticks).map_err(|_|SaveError::CorruptChunk)?,origin:Vec3::new(f32::from_bits(bits[0]),f32::from_bits(bits[1]),f32::from_bits(bits[2])),center},
            3=>Phase::Trial{level,ticks},
            _=>return Err(SaveError::CorruptChunk),
        };
        let record=SavedOmen{phase,captain_claimed:claimed,remainder};
        if extended!=(remainder!=0||record.pending()){return Err(SaveError::CorruptChunk);}
        record.restore(w).ok_or(SaveError::CorruptChunk)?;
        e.saved_omen=Some(record);
    }
    if e.agouro > TRIAL_OMEN_I_TICKS {
        return Err(SaveError::CorruptChunk);
    }
    while !b.is_empty() {
        let (x, z) = (read!(i32), read!(i32));
        let p = plano(w.seed, x.div_euclid(16), z.div_euclid(16)).0;
        let mut c = Ciclo {
            espera: read!(u32),
            restantes: read!(u16),
            pausa: read!(u16),
            sombrio: flag(&mut b)?,
            ..Default::default()
        };
        let n = read!(u8);
        if (x, z) != (p.x, p.z)
            || n > 64
            || c.espera > RECARGA
            || c.pausa > 40
            || c.restantes > 6 + 2 * n as u16
            || (n == 0) != (c.restantes == 0)
            || c.espera > 0 && n != 0
        {
            return Err(SaveError::CorruptChunk);
        }
        for _ in 0..n {
            if !c.participantes.insert(read!(u64)) {
                return Err(SaveError::CorruptChunk);
            }
        }
        for _ in 0..read!(u32) {
            if !c.abertos.insert((flag(&mut b)?, read!(u64))) {
                return Err(SaveError::CorruptChunk);
            }
        }
        if e.salas.insert((x, z), c).is_some() {
            return Err(SaveError::CorruptChunk);
        }
    }
    w.camaras = e;
    Ok(g)
}

#[cfg(all(test,feature="qa-omen-app"))]
#[test]
fn omn1_exact_phase_and_legacy_bytes(){
    use crate::omen_qa::{Phase,SavedOmen,APP_SEED,APP_MARK};
    let mut w=World::new(APP_SEED);w.set_block_quiet(APP_MARK,crate::block::GOLD_BLOCK);
    let legacy=world_to_bytes(&w);assert_ne!(save_version_of(&legacy),Some(VERSION));
    let c=crate::village::village_center(APP_SEED,(0,0)).unwrap();
    let origin=Vec3::new(c.x as f32+0.5,c.y as f32+1.,c.z as f32+0.5);
    let phases=[Phase::None,Phase::Bad{level:1,ticks:119999},Phase::Raid{level:1,ticks:2,origin,center:c},Phase::Trial{level:1,ticks:17999}];
    let mut bad_fixture=None;
    for phase in phases{
        let saved=SavedOmen{phase,captain_claimed:true,remainder:0};w.camaras.saved_omen=Some(saved);
        assert!(validate_live_omen(&w,&[]).is_ok());
        let bytes=world_to_bytes(&w);assert_eq!(save_version_of(&bytes),Some(VERSION));
        let got=game_from_bytes(&bytes).unwrap();assert_eq!(got.world.camaras.saved_omen,Some(saved));
        assert_eq!(world_to_bytes(&got.world),bytes);
        if matches!(phase,Phase::Bad{..}){bad_fixture=Some(bytes);}
    }
    w.camaras.saved_omen=None;assert_eq!(world_to_bytes(&w),legacy);
    let bytes=bad_fixture.unwrap();let inner=u64::from_le_bytes(bytes[8..16].try_into().unwrap())as usize;let at=16+inner;let om=at+5;
    assert_eq!(&bytes[om..om+4],OMEN_TAG);assert_eq!(bytes[at],2);assert_eq!(&bytes[at+1..at+5],&[0;4]);assert_eq!(bytes.len()-om-4,35);
    for (offset,patch) in [(at,vec![3]),(om,vec![b'X']),(om+4,vec![4]),(om+5,vec![2]),(om+6,vec![0;4]),(om+10,1f32.to_le_bytes().to_vec()),(om+34,vec![2])]{
        let mut bad=bytes[..bytes.len()-4].to_vec();bad[offset..offset+patch.len()].copy_from_slice(&patch);bad.extend(crc32(&bad).to_le_bytes());
        assert!(game_from_bytes(&bad).is_err());
    }
    let active=SavedOmen{phase:Phase::Trial{level:1,ticks:17999},captain_claimed:false,remainder:500000007};
    w.camaras.saved_omen=Some(active);let ext=world_to_bytes(&w);let off=16+u64::from_le_bytes(ext[8..16].try_into().unwrap())as usize+5;
    assert_eq!(&ext[off..off+4],OMEN2_TAG);assert_eq!(ext.len()-off-4,39);let read=game_from_bytes(&ext).unwrap();assert_eq!(read.world.camaras.saved_omen,Some(active));assert_eq!(world_to_bytes(&read.world),ext);
    for bad_remainder in [0u32,1_000_000_000,u32::MAX]{let mut bad=ext[..ext.len()-4].to_vec();bad[off+35..off+39].copy_from_slice(&bad_remainder.to_le_bytes());bad.extend(crc32(&bad).to_le_bytes());assert!(game_from_bytes(&bad).is_err());}
    let pending=SavedOmen{phase:Phase::Raid{level:1,ticks:0,origin,center:c},captain_claimed:true,remainder:0};w.camaras.saved_omen=Some(pending);let quarantine=world_to_bytes(&w);let got=game_from_bytes(&quarantine).unwrap();assert_eq!(got.world.camaras.saved_omen,Some(pending));assert_eq!(pending.restore(&got.world).unwrap().phase(),Phase::None);assert_eq!(world_to_bytes(&got.world),quarantine);
    if let Ok(path)=std::env::var("TECHCRAFT_TEST_OMN1_PATH"){
        std::fs::write(&path,&bytes).unwrap();std::fs::write(format!("{path}.legacy"),&legacy).unwrap();std::fs::write(format!("{path}.omn2"),&ext).unwrap();
    }
    println!("OMN2_CORE_OK fractional_exact1 malformed3 pending_exact1 zero_legacy1");
    println!("OMN1_CORE_OK exact4 malformed7 legacy_identical1");
}
#[cfg(all(test,feature="qa-omen-app"))]
#[test]
fn omn_scope_refuses_independent_shk_archive_even_without_items(){
    use crate::omen_qa::{Phase,SavedOmen,APP_SEED,APP_MARK};
    let mut w=World::new(APP_SEED);w.set_block_quiet(APP_MARK,crate::block::GOLD_BLOCK);
    let plain=world_to_bytes(&w);let got=game_from_bytes(&plain).unwrap();assert!(super::validate_shulker_astra_scope(&got).is_ok());
    let items=crate::item::ItemRegistry::new();let boxes=crate::shulker_box::ShulkerBoxes::default();
    assert_eq!(super::shulker_box_profile::seal(&plain,&boxes,&[],&items).unwrap(),plain);
    let center=crate::village::village_center(APP_SEED,(0,0)).unwrap();
    let origin=Vec3::new(center.x as f32+0.5,center.y as f32+1.,center.z as f32+0.5);
    for record in [
        SavedOmen{phase:Phase::None,captain_claimed:true,remainder:0},
        SavedOmen{phase:Phase::Bad{level:1,ticks:120000},captain_claimed:false,remainder:0},
        SavedOmen{phase:Phase::Trial{level:1,ticks:17999},captain_claimed:false,remainder:500000007},
        SavedOmen{phase:Phase::Raid{level:1,ticks:0,origin,center},captain_claimed:true,remainder:0},
    ]{
        w.camaras.saved_omen=Some(record);
        let bytes=world_to_bytes(&w);let got=game_from_bytes(&bytes).unwrap();
        assert!(!has_claims(&got));assert!(got.world.camaras.salas.is_empty());
        assert_eq!(got.world.camaras.saved_omen,Some(record));
        assert!(matches!(super::validate_shulker_astra_scope(&got),Err(SaveError::CorruptChunk)));
        assert!(matches!(super::shulker_box_profile::seal(&bytes,&boxes,&[],&items),Err(SaveError::CorruptChunk)));
        assert_eq!(world_to_bytes(&got.world),bytes);
    }
    w.camaras.saved_omen=None;assert_eq!(world_to_bytes(&w),plain);assert!(super::validate_shulker_astra_scope(&game_from_bytes(&plain).unwrap()).is_ok());
    println!("OMN_SHK_SCOPE_OK ordinary_unchanged=1 itemless_refused=4 actual_seal_refused=4 native_reopen_exact=4");
}

#[cfg(all(test,not(feature="qa-omen-app")))]
#[test]
fn omn1_old_reader_rejects_tag2_fixture(){
    let Ok(path)=std::env::var("TECHCRAFT_TEST_OMN1_PATH")else{return;};
    let bytes=std::fs::read(&path).unwrap();assert_eq!(save_version_of(&bytes),Some(VERSION));assert!(game_from_bytes(&bytes).is_err());
    let legacy=std::fs::read(format!("{path}.legacy")).unwrap();let got=game_from_bytes(&legacy).unwrap();assert_eq!(world_to_bytes(&got.world),legacy);
    let ext=std::fs::read(format!("{path}.omn2")).unwrap();assert!(game_from_bytes(&ext).is_err());
    println!("OMN1_OLD_READER_OK refused1 legacy_identical1");
    println!("OMN2_OLD_READER_OK refused1");
}
