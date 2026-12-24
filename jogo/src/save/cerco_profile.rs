//! V125: envelope condicional do cerco à vila (PR #156).
//!
//! A frente usa bloco/item 3600 (sino) e estado que o codec
//! antigo não conhece (presságio, herói, invasão em ondas e
//! os invasores vivos). Este envelope só aparece quando há
//! claim — sino em pilha alcançável ou em chunk editado — ou
//! estado de cerco não vazio, e certifica assinatura das
//! pilhas e contagem de sinos, no padrão da fauna (v124).
//! Sem claim e sem cerco, o arquivo sai byte a byte como
//! antes (sem forçar a v125).
//!
//! Ordem dos envelopes (fora -> dentro): cidade QA (CTS1) ->
//! câmaras QA (CAM1) -> v125 cerco -> v124 fauna infernal ->
//! v123 panda -> v122 urso -> v121 raposa -> v120 abelha ->
//! v119 cobre -> v118 golfinho -> v116 tartaruga -> v115
//! vela/corda -> v114 enfeite -> resto -> v113 nativa.

use super::*;
use crate::cerco::{Estado, Invasao, Membro, ESPECIES_ONDA, LIMITE_ONDA};
use crate::mansao::MoradorSalvo;

const TAG: &[u8; 4] = b"CER1";
const FOOT: &[u8; 4] = b"CERF";
// Exact CER1 body: tag/count/signature/blocks (16), two f32
// timers (8), defeat/presence flags (2), member count (1).
// Optional invasion: 3 i32 + 3 u8 + f32 (19).
// Each member: kind u8 + id u64 + 5 f32 + captain flag (30).
const CER_BASE_LEN: usize = 27;
const CER_RAID_LEN: usize = 19;
const CER_MEMBER_LEN: usize = 30;
// Extensão opcional dos moradores positivos da mansão: cabeçalho8,
// registro 41 bytes. V125 legado lê sem inferir sobreviventes.
const MANSION_TAG:&[u8;4]=b"MNS1";
const MANSION_ROW_LEN:usize=41;
pub(super) const VERSION: u32 = 125;

fn novo(stack: ItemStack) -> bool {
    crate::cerco::is_new_item(stack.item)
}

fn sinos(world: &World) -> u32 {
    let mut total = 0u32;
    for chunk in world.chunks() {
        if !chunk.edited {
            continue;
        }
        for &id in chunk.blocks() {
            if crate::cerco::is_new_block(id) {
                total += 1;
            }
        }
    }
    total
}

fn contagem_sinos<'a>(worlds: impl Iterator<Item = &'a World>) -> u32 {
    worlds.map(sinos).sum()
}

fn superficie<'a>(
    world: &'a World,
    others: &'a [(&World, &SaveExtras)],
) -> Option<&'a World> {
    std::iter::once(world)
        .chain(others.iter().map(|(w, _)| *w))
        .find(|w| w.dimension == Dimension::Overworld)
}

pub(super) fn has_claims(game: &SaveGame) -> bool {
    !fish_bucket_profile::loaded_claims(game, novo).is_empty()
        || contagem_sinos(
            std::iter::once(&game.world).chain(game.others.iter().map(|d| &d.world)),
        ) > 0
}

/// The App uses the fallible discoveries writer. Refuse invalid live
/// provenance before serialization/rename, including an inactive Overworld.
pub(super) fn validate_mansion_live(world:&World,extras:&SaveExtras,others:&[(&World,&SaveExtras)])->Result<(),SaveError>{
    let Some((w,e))=std::iter::once((world,extras)).chain(others.iter().copied()).find(|(w,_)|w.dimension==Dimension::Overworld)else{return Ok(());};
    let records=&w.cerco.moradores_mansao;
    if records.is_empty(){return Ok(());}
    let state=e.structures.ok_or(SaveError::CorruptChunk)?;
    let mut ids:std::collections::HashSet<u64>=w.cerco.membros.iter().map(|m|m.id).collect();
    if let Some(v)=&e.village{ids.extend(v.mobs.iter().filter(|m|m.kind.is_village_mob()&&m.health>0.).map(|m|m.id));}
    let mut previous=None;
    for &r in records{
        let post=(r.post.x,r.post.y,r.post.z);
        if previous.is_some_and(|p|p>=post)||!ids.insert(r.id)||crate::mansao::restaurar_morador(w.seed,r,state).is_none(){return Err(SaveError::CorruptChunk);}
        previous=Some(post);
    }
    Ok(())
}

pub(super) fn wrap(
    mut base: Vec<u8>,
    world: &World,
    player: Option<&PlayerSave>,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
) -> Vec<u8> {
    let Some(superficie) = superficie(world, others) else {
        return base;
    };
    let estado = &superficie.cerco;
    let stacks = fish_bucket_profile::live_claims(player, world, extras, others, novo);
    let blocos = contagem_sinos(
        std::iter::once(world).chain(others.iter().map(|(w, _)| *w)),
    );
    if estado.vazio() && stacks.is_empty() && blocos == 0 {
        return base;
    }
    let (count, signature) = fish_bucket_profile::claims_signature(&stacks);
    let inner = save_version_of(&base).expect("DVXL writer");
    debug_assert!(inner != VERSION && supported_disk_version(inner));
    base.truncate(base.len() - 4);
    let start = base.len();
    base.extend_from_slice(TAG);
    base.extend_from_slice(&count.to_le_bytes());
    base.extend_from_slice(&signature.to_le_bytes());
    base.extend_from_slice(&blocos.to_le_bytes());
    base.extend_from_slice(&estado.pressagio.to_le_bytes());
    base.extend_from_slice(&estado.heroi.to_le_bytes());
    base.push(estado.derrota as u8);
    base.push(estado.invasao.is_some() as u8);
    if let Some(r) = &estado.invasao {
        for x in [r.centro.x, r.centro.y, r.centro.z] {
            base.extend_from_slice(&x.to_le_bytes());
        }
        base.extend_from_slice(&[r.onda, r.total, r.inicial]);
        base.extend_from_slice(&r.espera.to_le_bytes());
    }
    let membros: Vec<&Membro> = estado.membros.iter().take(LIMITE_ONDA).collect();
    base.push(membros.len() as u8);
    for m in membros {
        let codigo = ESPECIES_ONDA
            .iter()
            .position(|k| *k == m.kind)
            .unwrap_or(0) as u8;
        base.push(codigo);
        base.extend_from_slice(&m.id.to_le_bytes());
        for x in [m.pos.x, m.pos.y, m.pos.z, m.yaw, m.health] {
            base.extend_from_slice(&x.to_le_bytes());
        }
        base.push(m.capitao as u8);
    }
    if !estado.moradores_mansao.is_empty(){
        base.extend_from_slice(MANSION_TAG);base.extend((estado.moradores_mansao.len()as u32).to_le_bytes());
        for r in &estado.moradores_mansao{
            base.push(match r.kind{MobKind::Evoker=>0,MobKind::Vindicator=>1,_=>255});
            base.extend(r.id.to_le_bytes());for n in [r.post.x,r.post.y,r.post.z]{base.extend(n.to_le_bytes());}
            for f in [r.pos.x,r.pos.y,r.pos.z,r.yaw,r.health]{base.extend(f.to_le_bytes());}
        }
    }
    let n = (base.len() - start) as u32;
    base.extend_from_slice(&n.to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());
    base.extend_from_slice(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    base
}

fn flag(r: &mut Reader) -> Result<bool, SaveError> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(SaveError::CorruptChunk),
    }
}

fn tempo(r: &mut Reader, max: f32) -> Result<f32, SaveError> {
    let v = r.f32()?;
    if v.is_finite() && (0.0..=max).contains(&v) {
        Ok(v)
    } else {
        Err(SaveError::CorruptChunk)
    }
}

pub(super) fn open(data: &[u8]) -> Result<SaveGame, SaveError> {
    if data.len() < 8 + 32 + 12 + 4 || save_version_of(data) != Some(VERSION) {
        return Err(SaveError::CorruptChunk);
    }
    let (body, check) = data.split_at(data.len() - 4);
    if crc32(body) != u32::from_le_bytes(check.try_into().unwrap()) {
        return Err(SaveError::ChecksumMismatch);
    }
    let f = body.len() - 12;
    if &body[f + 8..] != FOOT {
        return Err(SaveError::CorruptChunk);
    }
    let n = u32::from_le_bytes(body[f..f + 4].try_into().unwrap()) as usize;
    let inner = u32::from_le_bytes(body[f + 4..f + 8].try_into().unwrap());
    #[cfg(feature = "qa-camaras")]
    if inner == camaras::VERSION {
        return Err(SaveError::CorruptChunk); // CAM1 é sempre mais externo
    }
    if n < CER_BASE_LEN || inner == VERSION
        || !supported_disk_version(inner)
    {
        return Err(SaveError::CorruptChunk);
    }
    let start = f.checked_sub(n).filter(|&i| i >= 8).ok_or(SaveError::CorruptChunk)?;
    let mut base = body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    // A cadeia interna não passa pela checagem de claim do
    // cerco: quem certifica é este envelope.
    let mut game = game_from_bytes_sem_cerco(&base)?;
    let mut r = Reader { data: &body[start..f], at: 0 };
    if r.take(4)? != TAG {
        return Err(SaveError::CorruptChunk);
    }
    let stack_count = r.u32()?;
    let signature = r.u32()?;
    let blocos_gravados = r.u32()?;
    let mut estado = Estado {
        pressagio: tempo(&mut r, crate::cerco::PRESSAGIO_SECS)?,
        heroi: tempo(&mut r, crate::cerco::HEROI_SECS)?,
        derrota: flag(&mut r)?,
        ..Default::default()
    };
    if flag(&mut r)? {
        let centro = IVec3::new(r.i32()?, r.i32()?, r.i32()?);
        let (onda, total, inicial) = (r.u8()?, r.u8()?, r.u8()?);
        let espera = tempo(&mut r, 3.0)?;
        if !matches!(total, 3 | 5 | 7)
            || onda > total
            || inicial as usize > LIMITE_ONDA
            || centro.x.unsigned_abs() > 30_000_000
            || centro.z.unsigned_abs() > 30_000_000
            || !(0..256).contains(&centro.y)
        {
            return Err(SaveError::CorruptChunk);
        }
        estado.invasao = Some(Invasao { centro, onda, total, espera, inicial });
    }
    let q = r.u8()? as usize;
    let exact = CER_BASE_LEN + estado.invasao.is_some() as usize * CER_RAID_LEN + q * CER_MEMBER_LEN;
    if q > LIMITE_ONDA || (q > 0 && estado.invasao.is_none()) || n < exact {
        return Err(SaveError::CorruptChunk);
    }
    for _ in 0..q {
        let codigo = r.u8()? as usize;
        let kind = *ESPECIES_ONDA.get(codigo).ok_or(SaveError::CorruptChunk)?;
        let id = r.u64()?;
        let pos = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
        let (yaw, health) = (r.f32()?, r.f32()?);
        let capitao = flag(&mut r)?;
        if id == 0
            || !pos.x.is_finite() || !pos.y.is_finite() || !pos.z.is_finite()
            || pos.x.abs() > 30_000_000.0 || pos.z.abs() > 30_000_000.0
            || !(0.0..256.0).contains(&pos.y)
            || !yaw.is_finite()
            || !health.is_finite() || health <= 0.0 || health > 100.0
        {
            return Err(SaveError::CorruptChunk);
        }
        estado.membros.push(Membro { kind, id, pos, yaw, health, capitao });
    }
    if r.at < r.data.len() {
        if r.take(4)?!=MANSION_TAG{return Err(SaveError::CorruptChunk);}
        let count=r.u32()? as usize;
        if count==0||count.checked_mul(MANSION_ROW_LEN)!=Some(r.data.len()-r.at){return Err(SaveError::CorruptChunk);}
        // O mesmo conjunto de tombstones já autenticado limita os
        // registros possíveis; não gasta memória em contador inventado.
        let structure=if game.world.dimension==Dimension::Overworld{&game.structures}else{
            &game.others.iter().find(|d|d.dimension==Dimension::Overworld).ok_or(SaveError::CorruptChunk)?.structures
        };
        if count>structure.delivered.len(){return Err(SaveError::CorruptChunk);}
        let mut ids=std::collections::HashSet::new();
        for _ in 0..count{
            let kind=match r.u8()?{0=>MobKind::Evoker,1=>MobKind::Vindicator,_=>return Err(SaveError::CorruptChunk)};
            let id=r.u64()?;let post=IVec3::new(r.i32()?,r.i32()?,r.i32()?);
            let pos=Vec3::new(r.f32()?,r.f32()?,r.f32()?);let (yaw,health)=(r.f32()?,r.f32()?);
            if post.x.unsigned_abs()>30_000_000||post.z.unsigned_abs()>30_000_000||!(0..crate::chunk::WORLD_HEIGHT).contains(&post.y)
                ||!ids.insert(id)||estado.moradores_mansao.last().is_some_and(|p:&MoradorSalvo|(p.post.x,p.post.y,p.post.z)>=(post.x,post.y,post.z)){
                return Err(SaveError::CorruptChunk);
            }
            estado.moradores_mansao.push(MoradorSalvo{kind,id,post,pos,yaw,health});
        }
    }
    if r.at != r.data.len() {return Err(SaveError::CorruptChunk);}
    let stacks = fish_bucket_profile::loaded_claims(&game, novo);
    let (count, sig) = fish_bucket_profile::claims_signature(&stacks);
    let blocos = contagem_sinos(
        std::iter::once(&game.world).chain(game.others.iter().map(|d| &d.world)),
    );
    if count != stack_count || sig != signature || blocos != blocos_gravados {
        return Err(SaveError::CorruptChunk);
    }
    // Estado e invasores voltam para a dimensão principal,
    // esteja o jogador nela ou não.
    let mut invasores = estado.restaurar();
    let (w,structure,mobs)=if game.world.dimension==Dimension::Overworld{
        (&mut game.world,&game.structures,&mut game.village_mobs)
    }else if let Some(d)=game.others.iter_mut().find(|d|d.dimension==Dimension::Overworld){
        (&mut d.world,&d.structures,&mut d.village_mobs)
    }else{return Err(SaveError::CorruptChunk);};
    let mut ids:std::collections::HashSet<u64>=mobs.iter().chain(invasores.iter()).map(|m|m.id).collect();
    for &r in &estado.moradores_mansao{
        if !ids.insert(r.id){return Err(SaveError::CorruptChunk);}
        invasores.push(crate::mansao::restaurar_morador(w.seed,r,structure).ok_or(SaveError::CorruptChunk)?);
    }
    w.cerco=estado;mobs.extend(invasores);
    game.versao = VERSION;
    Ok(game)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec3;

    fn mansion42()->crate::mansao::MansionPlan{
        for rz in -10..=10{for rx in -10..=10{if let Some(p)=crate::mansao::mansion_plan(42,(rx,rz)){return p;}}}
        panic!("mansão seed42 ausente")
    }
    fn resident_chunks(w:&mut World,p:&crate::mansao::MansionPlan){
        let center=ChunkPos::from_world(p.center.x,p.center.z);
        for dz in -3..=3{for dx in -3..=3{w.ensure_chunk(center.offset(dx,dz));}}
    }
    fn mansion_bytes(w:&World,chests:&HashMap<IVec3,ChestState>,structures:&StructureState)->Vec<u8>{
        let furnaces=HashMap::new();let buttons=HashMap::new();let enchants=HashMap::new();let anvils=HashMap::new();
        game_to_bytes_extras(w,None,&SaveExtras{furnaces:&furnaces,chests,button_timers:&buttons,enchanting:&enchants,anvils:&anvils,
            tech:None,village:None,endgame:None,structures:Some(structures),brewing:None,wither:None,beacons:None})
    }
    #[test]
    fn mansao_mns1_moradores_vivos_e_saque_unico_reabrem(){
        let plan=mansion42();let mut w=World::new(42);resident_chunks(&mut w,&plan);
        let items=ItemRegistry::new();let mut chests=HashMap::new();let mut mobs=Vec::new();let mut structures=StructureState::default();
        let p=Vec3::new(plan.center.x as f32,plan.center.y as f32+6.,plan.center.z as f32);
        let (c,m)=crate::mansao::activate_mansion(42,&w,&mut chests,&mut mobs,&mut structures,&items,p,|_|{});
        assert_eq!(c,plan.chests.len());assert_eq!(m,plan.evokers.len()+plan.vindicators.len());assert!(m>2);
        let mut ids=std::collections::HashSet::new();assert!(mobs.iter().all(|m|ids.insert(m.id)&&m.mansion_post.is_some()));
        let dead=mobs.remove(0).id;let damaged=mobs[0].id;mobs[0].health=7.5;mobs[0].pos.x+=0.25;mobs[0].yaw=1.25;
        let chest=plan.chests[0].0;assert!(chests.get_mut(&chest).unwrap().slots[0].take().is_some());let remaining=chests[&chest].clone();
        w.cerco.snapshot(&mobs);let expected=w.cerco.moradores_mansao.clone();let bytes=mansion_bytes(&w,&chests,&structures);
        let mut extras=SaveExtras{furnaces:&HashMap::new(),chests:&chests,button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),
            tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let player=PlayerSave::new(p,0.,0.,p,SurvivalState::new());let weather=Weather::new(42);let progress=DiscoverySave::default();
        assert!(game_to_bytes_with_discoveries(42,&w,&player,&extras,&[],&weather,None,&progress).is_err());
        extras.structures=Some(&structures);
        assert!(game_to_bytes_with_discoveries(42,&w,&player,&extras,&[],&weather,None,&progress).is_ok());
        assert_eq!(save_version_of(&bytes),Some(VERSION));let mut got=game_from_bytes(&bytes).unwrap();
        assert_eq!(got.world.cerco.moradores_mansao,expected);assert_eq!(got.village_mobs.len(),m-1);
        assert!(!got.village_mobs.iter().any(|m|m.id==dead));let d=got.village_mobs.iter().find(|m|m.id==damaged).unwrap();
        assert_eq!(d.health,7.5);assert_eq!(d.yaw,1.25);assert_eq!(d.home_center,Some(plan.center));assert!(d.mansion_post.is_some());
        resident_chunks(&mut got.world,&plan);
        assert_eq!(crate::mansao::activate_mansion(42,&got.world,&mut got.chests,&mut got.village_mobs,&mut got.structures,&items,p,|_|{}),(0,0));
        assert_eq!(got.chests[&chest],remaining);
        // Reader antigo/ambíguo: cauda MNS1 retirada com CRC válido
        // preserva os tombstones e loot, sem materializar moradores.
        let f=bytes.len()-16;let tag=f-8-expected.len()*MANSION_ROW_LEN;assert_eq!(&bytes[tag..tag+4],MANSION_TAG);
        let start=f-u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
        let tail=|prefix:&[u8]|{let mut b=prefix.to_vec();b.extend(((b.len()-start)as u32).to_le_bytes());b.extend(&bytes[f+4..f+12]);b.extend(crc32(&b).to_le_bytes());b};
        let mut legacy=game_from_bytes(&tail(&bytes[..tag])).unwrap();assert!(legacy.world.cerco.moradores_mansao.is_empty());assert!(legacy.village_mobs.is_empty());
        resident_chunks(&mut legacy.world,&plan);assert_eq!(crate::mansao::activate_mansion(42,&legacy.world,&mut legacy.chests,&mut legacy.village_mobs,&mut legacy.structures,&items,p,|_|{}),(0,0));
        assert_eq!(legacy.chests[&chest],remaining);
        // CRC válido não autoriza espécie, id, posto, HP ou contagem falsos.
        for (at,patch) in [(tag+8,vec![2]),(tag+9,vec![0;8]),(tag+17,vec![0;12]),(tag+45,1000f32.to_le_bytes().to_vec()),(tag+4,0u32.to_le_bytes().to_vec())]{
            let mut b=bytes[..f].to_vec();b[at..at+patch.len()].copy_from_slice(&patch);assert!(game_from_bytes(&tail(&b)).is_err());
        }
        println!("MANSION_MNS1_OK spawned={m} living={} dead=1 damaged=1 loot_once=1 legacy_no_resurrection=1 corrupt5=1",m-1);
    }

    #[test]
    fn cerco_v125_condicional_e_sem_claim_e_legado() {
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, SurvivalState::new());
        // Sem claim e sem cerco: legado, sem forçar a v125.
        let limpo = World::new(4242);
        let legado = game_to_bytes(&limpo, Some(&plain), &empty);
        assert_ne!(save_version_of(&legado), Some(VERSION));
        assert!(game_from_bytes(&legado).is_ok());

        // Sino plantado + presságio + invasão com invasores.
        let mut world = World::new(4242);
        let at = IVec3::new(3, 120, 3);
        world.set_block_quiet(at, crate::cerco::BLOCO_SINO);
        world.cerco.pressagio = 1234.0;
        world.cerco.invasao = Some(Invasao {
            centro: IVec3::new(10, 120, 10),
            onda: 2,
            total: 5,
            espera: 1.0,
            inicial: 3,
        });
        world.cerco.membros = vec![
            Membro {
                kind: MobKind::Ravager,
                id: 77,
                pos: Vec3::new(12.5, 121.0, 10.5),
                yaw: 1.0,
                health: 55.0,
                capitao: false,
            },
            Membro {
                kind: MobKind::Pillager,
                id: 78,
                pos: Vec3::new(14.5, 121.0, 10.5),
                yaw: 0.0,
                health: 24.0,
                capitao: true,
            },
        ];
        let items = ItemRegistry::new();
        let mut survival = SurvivalState::new();
        survival.inventory.slots[0] =
            Some(ItemStack::new(&items, crate::cerco::ITEM_SINO, 1));
        let player = PlayerSave::new(eye, 0.0, 0.0, eye, survival);
        let bytes = game_to_bytes(&world, Some(&player), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let got = game_from_bytes(&bytes).expect("save v125 abre");
        assert_eq!(got.world.get_block(at), crate::cerco::BLOCO_SINO);
        assert_eq!(got.world.cerco.pressagio, 1234.0);
        assert_eq!(got.world.cerco.invasao.unwrap().onda, 2);
        let invasores: Vec<_> =
            got.village_mobs.iter().filter(|m| m.cerco.onda).collect();
        assert_eq!(invasores.len(), 2);
        assert!(invasores.iter().any(|m| m.kind == MobKind::Ravager && m.health == 55.0));
        assert!(invasores.iter().any(|m| m.cerco.capitao));
        // Regravar o carregado (com snapshot dos vivos) reproduz.
        let mut got = got;
        let vivos = got.village_mobs.clone();
        got.world.cerco.snapshot(&vivos);
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
        // Envelope removido à mão: recusado (sino sem v125).
        let n = u32::from_le_bytes(bytes[bytes.len() - 16..bytes.len() - 12].try_into().unwrap())
            as usize;
        let start = bytes.len() - 16 - n;
        let inner =
            u32::from_le_bytes(bytes[bytes.len() - 12..bytes.len() - 8].try_into().unwrap());
        let mut stripped = bytes[..start].to_vec();
        stripped[4..8].copy_from_slice(&inner.to_le_bytes());
        let crc = crc32(&stripped);
        stripped.extend_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&stripped).is_err());
        // Byte adulterado: CRC recusa.
        let mut adulterado = bytes.clone();
        adulterado[20] ^= 1;
        assert!(game_from_bytes(&adulterado).is_err());
        println!("CERCO_SAVE_OK v125_condicional=1 legado_sem_claim=1 downgrade_recusado=1");
    }
    #[test]
    fn cerco_v125_bell_and_state_without_invasion_roundtrip() {
        let empty = HashMap::new();
        let bell = crate::cerco::BLOCO_SINO;
        let at = IVec3::new(3,120,3);
        let size = |b:&[u8]| u32::from_le_bytes(b[b.len()-16..b.len()-12].try_into().unwrap()) as usize;
        let mut ordinary=World::new(42);
        ordinary.set_block_quiet(at,bell);
        let bytes=world_to_bytes(&ordinary);
        assert_eq!(save_version_of(&bytes),Some(VERSION));assert_eq!(size(&bytes),CER_BASE_LEN);
        let loaded=game_from_bytes(&bytes).expect("bell without invasion");
        assert_eq!(loaded.world.get_block(at),bell);assert!(loaded.world.cerco.vazio());
        assert_eq!(world_to_bytes(&loaded.world),bytes);

        let mut infernal=World::new_dimension(42,Dimension::Infernal);
        infernal.set_block_quiet(at,bell);
        let surface=World::new(42);let end=World::new_dimension(42,Dimension::Final);
        let chests=HashMap::new();let buttons=HashMap::new();
        let enchanting=HashMap::new();let anvils=HashMap::new();
        let ex=SaveExtras{furnaces:&empty,chests:&chests,button_timers:&buttons,
            enchanting:&enchanting,anvils:&anvils,tech:None,village:None,endgame:None,
            structures:None,brewing:None,wither:None,beacons:None};
        let bytes=game_to_bytes_dimensions(42,&infernal,None,&ex,&[(&surface,&ex),(&end,&ex)]);
        assert_eq!(save_version_of(&bytes),Some(VERSION));assert_eq!(size(&bytes),CER_BASE_LEN);
        let loaded=game_from_bytes(&bytes).expect("bell in infernal; inactive overworld is present");
        assert_eq!(loaded.world.get_block(at),bell);
        let others:Vec<_>=loaded.others.iter().map(|d|(&d.world,&ex)).collect();
        assert_eq!(game_to_bytes_dimensions(42,&loaded.world,None,&ex,&others),bytes);

        for (bad,hero,defeat) in [(1234.0,0.0,false),(0.0,25.0,false),(0.0,0.0,true)]{
            let mut state=World::new(42);
            state.cerco.pressagio=bad;state.cerco.heroi=hero;state.cerco.derrota=defeat;
            let bytes=game_to_bytes(&state,None,&empty);
            assert_eq!(save_version_of(&bytes),Some(VERSION));assert_eq!(size(&bytes),CER_BASE_LEN);
            let loaded=game_from_bytes(&bytes).expect("state without invasion");
            assert_eq!(loaded.world.cerco.pressagio,bad);assert_eq!(loaded.world.cerco.heroi,hero);
            assert_eq!(loaded.world.cerco.derrota,defeat);assert!(loaded.world.cerco.invasao.is_none());
            assert_eq!(game_to_bytes(&loaded.world,None,&empty),bytes);
        }
        println!("CERCO_SAVE_EMPTY_RAID_OK bell=2 states=3 bytes=27 reopens=5 exact=5");
    }

    #[test]
    fn cerco_v125_exact_shape_refuses_truncated_or_extra_payload_with_valid_crc(){
        let mut w=World::new(42);w.cerco.pressagio=1234.;
        let valid=world_to_bytes(&w);let foot=valid.len()-16;
        let start=foot-CER_BASE_LEN;
        assert_eq!(&valid[start..start+4],TAG);
        let make=|payload:&[u8]|{
            let mut out=valid[..start].to_vec();
            out.extend_from_slice(payload);
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&valid[foot+4..foot+12]);
            let sum=crc32(&out);out.extend_from_slice(&sum.to_le_bytes());out
        };
        let p=&valid[start..foot];
        let mut extra=p.to_vec();extra.push(0);
        let mut bad_defeat=p.to_vec();bad_defeat[24]=2;
        let mut bad_presence=p.to_vec();bad_presence[25]=2;
        let mut claimed_raid=p.to_vec();claimed_raid[25]=1;
        let mut claimed_member=p.to_vec();claimed_member[26]=1;
        for payload in [&p[..26],&extra,&bad_defeat,&bad_presence,&claimed_raid,&claimed_member] {
            assert!(game_from_bytes(&make(payload)).is_err());
        }
        let mut corrupt_crc=valid.clone();corrupt_crc[start]^=1;
        assert!(game_from_bytes(&corrupt_crc).is_err());
        assert!(game_from_bytes(&valid).is_ok());
        println!("CERCO_SAVE_EXACT_SHAPE_OK invalid_recrc=6 bad_crc=1 control=1");
    }
}
