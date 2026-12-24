//! V114: envelope condicional dos enfeites de armadura.
//!
//! (A frente propôs v113, mas o allay/axolote/cabra já usa a
//! v113 nativa; no merge o envelope do enfeite foi renumerado
//! para v114 e envolve a v113 quando os dois coexistem.)
//!
//! O enfeite em si mora no byte alto livre do campo de
//! encantamentos do slot (ver `ferraria::Trim::code`), então o
//! corpo do save não muda de formato e save antigo (sem enfeite)
//! continua byte a byte igual. Este envelope só aparece quando há
//! alguma peça enfeitada: ele certifica quantas são (assinatura das
//! pilhas) e faz executável antigo recusar o arquivo em vez de
//! abrir e perder os enfeites em silêncio, no mesmo padrão dos
//! perfis de peixe/bloco de pedra vermelha.
//!
//! Cobertura da certificação: inventário/armadura/mão secundária/
//! baú do End do jogador, drops, molduras, fogueiras, baús,
//! fornalhas, bigornas, mesas de encantamento, suporte de poções,
//! máquinas/conduites/terminais/cinética e suportes de armadura,
//! nas três dimensões. Fora dela (SBX1, quatro slots adicionais do
//! funil QA e inventário privado de aldeão) a transferência é recusada
//! antes de consumir a pilha; nenhum arquivo legado pode certificar o
//! enfeite sozinho. Não remover o estado nem criar novo esquema.

use super::*;

const TAG: &[u8; 4] = b"TRM1";
const FOOT: &[u8; 4] = b"TRMF";
pub(super) const VERSION: u32 = 114;

fn trimmed(stack: ItemStack) -> bool {
    stack.trim.is_some()
}

fn live_claims_matching(
    player: Option<&PlayerSave>,
    world: &World,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
    accept:fn(ItemStack)->bool,
) -> Vec<ItemStack> {
    let mut claims = fish_bucket_profile::live_claims(player, world, extras, others, accept);
    for w in std::iter::once(world).chain(others.iter().map(|(w, _)| *w)) {
        for stand in w.armor_stands() {
            for stack in stand.armor.into_iter().flatten() {
                if accept(stack) {
                    claims.push(stack);
                }
            }
        }
    }
    claims
}

fn live_claims(player:Option<&PlayerSave>,world:&World,extras:&SaveExtras,others:&[(&World,&SaveExtras)])->Vec<ItemStack>{
    live_claims_matching(player,world,extras,others,trimmed)
}

/// Saving is a separate boundary from UI admission: direct callers must
/// not overwrite a world while an uncertified stack (or ambiguous high
/// weapon-enchant bits on armor) would be discarded by the writer.
pub(super) fn validate_live(player:Option<&PlayerSave>,world:&World,extras:&SaveExtras,others:&[(&World,&SaveExtras)],items:&ItemRegistry)->Result<(),SaveError>{
    let high_armor=|s:ItemStack|crate::ferraria::is_trimmable_item(s.item)&&(s.enchants.pack()>>24)!=0;
    let selected=|s:ItemStack|s.trim.is_some()||(crate::ferraria::is_trimmable_item(s.item)&&(s.enchants.pack()>>24)!=0);
    if live_claims_matching(player,world,extras,others,selected).into_iter().any(|s|high_armor(s)||!crate::item::persistable_stack(s,items)){
        return Err(SaveError::CorruptChunk);
    }
    for (w,e) in std::iter::once((world,extras)).chain(others.iter().copied()){
        if w.villager_farm.as_ref().is_some_and(|farm|farm.inventories.values().any(|inv|inv.slots.iter().flatten().any(|s|s.trim.is_some())))||
            e.tech.is_some_and(|tech|tech.kinetic.nodes.values().any(|n|n.hopper_extra_qa.as_ref().is_some_and(|tail|tail.iter().flatten().any(|s|s.trim.is_some())))){
            return Err(SaveError::CorruptChunk);
        }
    }
    Ok(())
}

fn loaded_claims(game: &SaveGame) -> Vec<ItemStack> {
    let mut claims = fish_bucket_profile::loaded_claims(game, trimmed);
    for w in std::iter::once(&game.world).chain(game.others.iter().map(|d| &d.world)) {
        for stand in w.armor_stands() {
            for stack in stand.armor.into_iter().flatten() {
                if trimmed(stack) {
                    claims.push(stack);
                }
            }
        }
    }
    claims
}

pub(super) fn has_claims(game: &SaveGame) -> bool {
    !loaded_claims(game).is_empty()
}

pub(super) fn wrap(
    mut base: Vec<u8>,
    world: &World,
    player: Option<&PlayerSave>,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
) -> Vec<u8> {
    let claims = live_claims(player, world, extras, others);
    if claims.is_empty() {
        return base;
    }
    let (count, signature) = fish_bucket_profile::claims_signature(&claims);
    let inner = save_version_of(&base).expect("DVXL writer");
    base.truncate(base.len() - 4);
    let start = base.len();
    base.extend_from_slice(TAG);
    base.extend_from_slice(&count.to_le_bytes());
    base.extend_from_slice(&signature.to_le_bytes());
    let n = (base.len() - start) as u32;
    base.extend_from_slice(&n.to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());
    base.extend_from_slice(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    base
}

pub(super) fn open(data: &[u8]) -> Result<SaveGame, SaveError> {
    if data.len() < 8 + 12 + 12 + 4 || save_version_of(data) != Some(VERSION) {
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
    if n != 12 || inner == VERSION || !supported_disk_version(inner) {
        return Err(SaveError::CorruptChunk);
    }
    let start = f.checked_sub(n).filter(|&i| i >= 8).ok_or(SaveError::CorruptChunk)?;
    let mut r = Reader { data: &body[start..f], at: 0 };
    if r.take(4)? != TAG {
        return Err(SaveError::CorruptChunk);
    }
    let count = r.u32()?;
    let signature = r.u32()?;
    if count == 0 {
        return Err(SaveError::CorruptChunk);
    }
    let mut base = body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    // O corpo interno pode trazer os envelopes de sempre (peixe,
    // tropical etc.); só o nosso fica de fora para não recursar.
    let game = game_from_bytes_without_trim(&base)?;
    if fish_bucket_profile::claims_signature(&loaded_claims(&game)) != (count, signature) {
        return Err(SaveError::CorruptChunk);
    }
    let reg = ItemRegistry::new();
    if loaded_claims(&game)
        .into_iter()
        .any(|s| !crate::item::persistable_stack(s, &reg))
    {
        return Err(SaveError::CorruptChunk);
    }
    let mut game = game;
    game.versao = VERSION;
    Ok(game)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::{ITEM_DIAMOND_CHESTPLATE, ITEM_GOLD_INGOT, ITEM_IRON_HELMET};
    use crate::math::Vec3;

    #[test]
    fn enfeite_persiste_e_save_sem_enfeite_nao_muda() {
        let items = ItemRegistry::new();
        let world = World::new(4242);
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let mut survival = SurvivalState::new();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, survival.clone());
        let legacy = game_to_bytes(&world, Some(&plain), &empty);

        let mut peitoral = ItemStack::new(&items, ITEM_DIAMOND_CHESTPLATE, 1);
        peitoral.trim = crate::ferraria::Trim::new(13, 2); // sentinela de ouro
        peitoral.enchants.set(crate::enchant::Enchantment::Protection, 4);
        survival.inventory.slots[0] = Some(peitoral);
        let mut capacete = ItemStack::new(&items, ITEM_IRON_HELMET, 1);
        capacete.trim = crate::ferraria::Trim::new(0, 5); // costa de diamante
        survival.armor[0] = Some(capacete);
        survival.inventory.slots[1] = Some(ItemStack::new(&items, ITEM_GOLD_INGOT, 3));
        let player = PlayerSave::new(eye, 0.0, 0.0, eye, survival);
        let bytes = game_to_bytes(&world, Some(&player), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let got = game_from_bytes(&bytes).expect("save com enfeite abre");
        let inv = &got.player.as_ref().unwrap().survival;
        assert_eq!(inv.inventory.slots[0], Some(peitoral));
        assert_eq!(inv.armor[0], Some(capacete));
        // Ida e volta exata.
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
        // Sem enfeite, o arquivo é o legado de sempre.
        let mut limpo = got.player.clone().unwrap();
        limpo.survival.inventory.slots[0] = None;
        limpo.survival.armor[0] = None;
        limpo.survival.inventory.slots[1] = None;
        assert_eq!(game_to_bytes(&got.world, Some(&limpo), &empty), legacy);
        // Envelope removido à mão: recusado, não perde enfeite calado.
        let start = bytes.len() - 4 - 12 - 12;
        let mut stripped = bytes[..start].to_vec();
        let inner = u32::from_le_bytes(bytes[bytes.len() - 12..bytes.len() - 8].try_into().unwrap());
        stripped[4..8].copy_from_slice(&inner.to_le_bytes());
        let crc = crc32(&stripped);
        stripped.extend_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&stripped).is_err());
    }

    #[test]
    fn enfeite_com_allay_v114_envolve_v113_e_sem_nenhum_e_legado() {
        use crate::farm_save::{FarmExtra, FarmRecord};
        use crate::item::ITEM_DIRT;
        use crate::mobs::MobKind;
        let items = ItemRegistry::new();
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let allay = FarmRecord {
            id: 3,
            kind: MobKind::Allay,
            pos: Vec3::new(3.0, 64.0, -2.0),
            yaw: 1.0,
            health: 4.0,
            juvenile_ticks: 0,
            cooldown_ticks: 0,
            sheared: false,
            wool_color: crate::dye_palette::DyeColor::White,
            egg_seconds_left: None,
            extra: Some(FarmExtra::Allay {
                given: Some(ItemStack::new(&items, ITEM_DIRT, 1)),
                carry: Some(ItemStack::new(&items, ITEM_DIRT, 5)),
            }),
        };
        let mut world = World::new(4242);
        world.set_farm_records(&[allay]).unwrap();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, SurvivalState::new());
        // Allay sozinho: v113 nativa, sem envelope de enfeite.
        let so_allay = game_to_bytes(&world, Some(&plain), &empty);
        assert_eq!(save_version_of(&so_allay), Some(SAVE_VERSION_RESTANTES));
        assert_eq!(SAVE_VERSION_RESTANTES, 113);
        assert_eq!(VERSION, 114);
        // Enfeite + allay: v114 por fora, v113 por dentro.
        let mut survival = SurvivalState::new();
        let mut peitoral = ItemStack::new(&items, ITEM_DIAMOND_CHESTPLATE, 1);
        peitoral.trim = crate::ferraria::Trim::new(13, 2);
        survival.inventory.slots[0] = Some(peitoral);
        let player = PlayerSave::new(eye, 0.0, 0.0, eye, survival);
        let bytes = game_to_bytes(&world, Some(&player), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let inner = u32::from_le_bytes(
            bytes[bytes.len() - 12..bytes.len() - 8].try_into().unwrap(),
        );
        assert_eq!(inner, SAVE_VERSION_RESTANTES);
        let got = game_from_bytes(&bytes).expect("enfeite+allay abre");
        assert_eq!(
            got.player.as_ref().unwrap().survival.inventory.slots[0],
            Some(peitoral)
        );
        let records = got.world.farm_records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].kind, MobKind::Allay);
        assert_eq!(records[0].extra, allay.extra);
        // Ida e volta exata com os dois.
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
        // Sem enfeite nem allay: legado, nem v113 nem v114.
        let limpo = World::new(4242);
        let legado = game_to_bytes(&limpo, Some(&plain), &empty);
        assert_ne!(save_version_of(&legado), Some(SAVE_VERSION_RESTANTES));
        assert_ne!(save_version_of(&legado), Some(VERSION));
        assert!(game_from_bytes(&legado).is_ok());
    }
}

#[cfg(test)]
mod trim_optional_carrier_tests {
    use super::*;
    use crate::{item::{ITEM_IRON_BOOTS,ITEM_BREAD,ITEM_DIAMOND},math::Vec3,shulker_box::{ShulkerBoxes,BoxOwner,BoxAnchor},villager_farm::PrivateInventory};
    fn boots(items:&ItemRegistry)->ItemStack {
        let mut s=ItemStack::new(items,ITEM_IRON_BOOTS,1);
        s.name=ItemName::new("V114 identity");s.durability=Some(37);
        s.enchants.set(crate::enchant::Enchantment::Protection,3);
        s.trim=crate::ferraria::Trim::new(2,4);s
    }
    #[test]
    fn trim_optional_box_admission_and_legacy_archive_refuse() {
        let items=ItemRegistry::new();let trim=boots(&items);assert!(crate::item::persistable_stack(trim,&items));
        let mut boxes=ShulkerBoxes::default();let id=boxes.create_packed().unwrap();
        let anchor=BoxAnchor{dimension:Dimension::Overworld,pos:IVec3::new(4,150,4)};boxes.place(id,anchor).unwrap();
        let ordinary=ItemStack::new(&items,ITEM_DIAMOND,3);assert!(boxes.click(anchor,0,Some(ordinary),false,&items).is_none());
        let insert=boxes.insert(anchor,trim,&items);let click=boxes.click(anchor,0,Some(trim),false,&items);
        // Force malformed in-memory source (only test accesses private rows),
        // and a genuine SBX1 legacy payload with recomputed CRC.
        boxes.records.get_mut(&id).unwrap().chest.slots[1]=Some(trim);
        let encoded=shulker_box_archive::encode(&boxes,[(id,BoxOwner::Placed(anchor))]);
        let mut legacy=b"SBX1".to_vec();legacy.extend_from_slice(&2u32.to_le_bytes());legacy.extend_from_slice(&1u32.to_le_bytes());
        legacy.extend_from_slice(&id.get().to_le_bytes());legacy.push(1);legacy.push(anchor.dimension.id());
        for n in [anchor.pos.x,anchor.pos.y,anchor.pos.z]{legacy.extend_from_slice(&n.to_le_bytes());}
        for slot in boxes.contents(id).unwrap().slots {write_slot(&mut legacy,slot);}
        legacy.extend_from_slice(&crc32(&legacy).to_le_bytes());
        let decoded=shulker_box_archive::decode(&legacy,[(id,BoxOwner::Placed(anchor))],&items);
        assert_eq!((insert,click),(Some(trim),Some(trim)),"no debit or exchange");
        assert_eq!(boxes.contents(id).unwrap().slots[0],Some(ordinary));
        assert!(encoded.is_err(),"old SBX1 cannot certify V114");assert!(decoded.is_err(),"legacy trim payload must fail closed");
    }
    #[test]
    fn trim_optional_hopper_tail_and_transfer_refuse() {
        use crate::{block::{HOPPER,CHEST},save::shulker_box_profile as profile};
        let items=ItemRegistry::new();let trim=boots(&items);let ordinary=ItemStack::new(&items,ITEM_DIAMOND,1);
        let mut w=World::new(890);let hp=IVec3::new(5,150,5);let source=hp+IVec3::new(0,1,0);
        w.set_block_quiet(hp,HOPPER);w.set_block_quiet(source,CHEST);
        let mut t=TechState::new();t.ensure_kinetic(hp);let mut boxes=ShulkerBoxes::default();
        let mut chest=ChestState::new();chest.slots[0]=Some(trim);chest.slots[1]=Some(ordinary);let mut chests=HashMap::from([(source,chest)]);
        for _ in 0..20 {t.tick_shulker_qa(&mut w,&mut chests,&mut boxes,0.05,&items,|_|true);}
        let source_after=chests[&source].slots[0];let moved=t.kinetic.nodes[&hp].hopper_slots_qa();
        t.kinetic.nodes.get_mut(&hp).unwrap().store_hopper_slots_qa([Some(ordinary),None,None,None,Some(trim)]);
        let collected=profile::collect_hopper_extensions([(&w,&t)]);
        assert_eq!(source_after,Some(trim));assert_eq!(moved,[Some(ordinary),None,None,None,None]);
        assert!(collected.is_err(),"V37/105 tail has no TRM1");
    }
    #[test]
    fn trim_optional_villager_refuses_armor_and_malformed_food() {
        let items=ItemRegistry::new();let trim=boots(&items);let mut food=ItemStack::new(&items,ITEM_BREAD,3);food.trim=trim.trim;
        let mut inv=PrivateInventory::default();assert_eq!(inv.insert(trim),1);assert!(inv.is_empty());
        assert_eq!(inv.insert(food),3);assert!(inv.is_empty());assert!(!crate::villager_farm::valid_stack(food));
        let plain=ItemStack::new(&items,ITEM_BREAD,3);assert_eq!(inv.insert(plain),0);assert_eq!(inv.slots[0],Some(plain));
    }
    #[test]
    fn trim_optional_invalid_high_code_cannot_silently_disappear() {
        let items=ItemRegistry::new();let mut plain=boots(&items);plain.trim=None;
        let mut raw=Vec::new();write_slot(&mut raw,Some(plain));let mut malformed=raw.clone();malformed[8]=255;
        assert!(crate::ferraria::Trim::from_code(255).is_none());
        assert!(Reader{data:&malformed,at:0}.slot(5).is_err());
        let w=World::new(123);let eye=Vec3::new(7.5,151.,8.5);let mut s=SurvivalState::new();s.inventory.slots[0]=Some(plain);
        let p=PlayerSave::new(eye,0.,0.,eye,s);let mut bytes=game_to_bytes(&w,Some(&p),&HashMap::new());
        let at=bytes.windows(raw.len()).position(|r|r==raw).unwrap();assert_eq!(bytes.windows(raw.len()).filter(|r|*r==raw).count(),1);
        let n=bytes.len();bytes[at+8]=255;let crc=crc32(&bytes[..n-4]);bytes[n-4..].copy_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&bytes).is_err(),"bare high byte invalid must not open as plain armor");
    }
    #[test]
    fn trim_optional_real_save_preflight_and_legacy_inner_coexist() {
        use crate::{block::{HOPPER,SHULKER_BOX_QA},save::shulker_box_profile as profile,villager_farm::FarmState};
        let items=ItemRegistry::new();let trim=boots(&items);let plain=ItemStack::new(&items,ITEM_DIAMOND,2);
        let mut w=World::new(890);let hp=IVec3::new(5,150,5);let box_pos=IVec3::new(6,150,5);
        w.set_block_quiet(hp,HOPPER);w.set_block_quiet(box_pos,SHULKER_BOX_QA);
        let mut tech=TechState::new();tech.ensure_kinetic(hp);
        let mut boxes=ShulkerBoxes::default();let id=boxes.create_packed().unwrap();
        boxes.place(id,BoxAnchor{dimension:w.dimension,pos:box_pos}).unwrap();
        let eye=Vec3::new(7.5,151.,8.5);let mut s=SurvivalState::new();s.inventory.slots[0]=Some(trim);
        let player=PlayerSave::new(eye,0.,0.,eye,s);
        let serialize=|w:&World,tech:&TechState| {
            let e=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:Some(tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            game_to_bytes_with_discoveries(w.seed,w,&player,&e,&[],&Weather::new(w.seed),None,&Default::default())
        };
        // A valid V114 inventory stack may coexist *inside* V36/V37; only
        // additional SBX1/tail carriers cannot originate TRM1.
        let inner=serialize(&w,&tech).unwrap();
        // The placed external shulker carrier is not certified by SaveExtras.
        // In QA-enabled readers both scopes conservatively retain their empty
        // state, in the exact order CTS1 -> CAM1 -> V114. Neither may replace
        // the private TRM1 certificate or weaken the legacy carrier checks.
        #[allow(unused_mut)]
        let mut trim_bytes=inner.clone();
        #[cfg(feature="qa-cidade-ancestral")]
        {
            assert_eq!(save_version_of(&trim_bytes),Some(u32::from_le_bytes(*b"CTS1")));
            let n=trim_bytes.len();let end=n-8;
            assert_eq!(crc32(&trim_bytes[..n-4]).to_le_bytes(),trim_bytes[n-4..]);
            let size=u32::from_le_bytes(trim_bytes[end..end+4].try_into().unwrap()) as usize;
            assert_eq!(size,17); // version + empty state, no NAT1/CQA1
            let start=end-size;
            let expected=if cfg!(feature="qa-camaras"){u32::from_le_bytes(*b"CAM1")}else{VERSION};
            assert_eq!(&trim_bytes[start..start+4],&expected.to_le_bytes());
            assert_eq!(&trim_bytes[start+4..end],&[0u8;13]);
            let mut next=trim_bytes[..start].to_vec();
            next[4..8].copy_from_slice(&expected.to_le_bytes());
            next.extend_from_slice(&crc32(&next).to_le_bytes());
            trim_bytes=next;
        }
        #[cfg(feature="qa-camaras")]
        {
            assert_eq!(save_version_of(&trim_bytes),Some(u32::from_le_bytes(*b"CAM1")));
            let n=trim_bytes.len();
            assert_eq!(crc32(&trim_bytes[..n-4]).to_le_bytes(),trim_bytes[n-4..]);
            let size=u64::from_le_bytes(trim_bytes[8..16].try_into().unwrap()) as usize;
            assert_eq!(n,16+size+5+4); // pending + Trial ticks, no rows
            assert_eq!(&trim_bytes[16+size..n-4],&[0u8;5]);
            trim_bytes=trim_bytes[16..16+size].to_vec();
        }
        assert_eq!(save_version_of(&trim_bytes),Some(VERSION));
        let n=trim_bytes.len();let start=n-28;
        assert_eq!(crc32(&trim_bytes[..n-4]).to_le_bytes(),trim_bytes[n-4..]);
        assert_eq!(&trim_bytes[n-8..n-4],FOOT);
        assert_eq!(&trim_bytes[n-16..n-12],&12u32.to_le_bytes());
        assert_eq!(&trim_bytes[start..start+4],TAG);
        let (count,signature)=fish_bucket_profile::claims_signature(&[trim]);
        assert_eq!(count,1);
        assert_eq!(&trim_bytes[start+4..start+8],&count.to_le_bytes());
        assert_eq!(&trim_bytes[start+8..start+12],&signature.to_le_bytes());
        let projected=game_from_bytes(&inner).unwrap();
        assert_eq!(projected.versao,VERSION);
        assert_eq!(projected.player.unwrap().survival.inventory.slots[0],Some(trim));
        // Strip only TRM1 and restore the actual inner header/CRC: even
        // without the conservative empty QA scopes, a bare trim is refused.
        let mut bare=trim_bytes[..start].to_vec();
        bare[4..8].copy_from_slice(&trim_bytes[n-12..n-8]);
        bare.extend_from_slice(&crc32(&bare).to_le_bytes());
        assert!(game_from_bytes(&bare).is_err());

        let legacy=profile::seal(&inner,&boxes,&[],&items).unwrap();
        assert_eq!(save_version_of(&legacy),Some(36));
        assert_eq!(u32::from_le_bytes(legacy[8..12].try_into().unwrap()) as usize,inner.len());
        assert_eq!(&legacy[legacy.len()-4-inner.len()..legacy.len()-4],inner.as_slice());
        let valid_tail=profile::HopperExtension{dimension:w.dimension.id(),pos:hp,tail:[None,None,None,Some(plain)]};
        let good=profile::seal_with_hoppers(&inner,&boxes,&[],&[valid_tail],&items).unwrap();
        assert_eq!(save_version_of(&good),Some(37));
        assert_eq!(u32::from_le_bytes(good[8..12].try_into().unwrap()) as usize,legacy.len());
        assert_eq!(&good[good.len()-4-legacy.len()..good.len()-4],legacy.as_slice());
        let (loaded,opened)=profile::open(&good,&items).unwrap();
        assert_eq!(loaded.versao,VERSION);
        assert_eq!(loaded.player.unwrap().survival.inventory.slots[0],Some(trim));
        assert_eq!(loaded.tech.kinetic.nodes[&hp].hopper_slots_qa()[4],Some(plain));
        assert!(opened.contents(id).unwrap().is_empty());
        let bad=profile::HopperExtension{tail:[None,None,None,Some(trim)],..valid_tail};
        assert!(profile::seal_with_hoppers(&inner,&boxes,&[],&[bad],&items).is_err());
        // A forged V37 file cannot hide a trim in its tail behind the
        // genuine V114 certificate for a separate player item.
        let mut forged=b"DVXL".to_vec();for n in [37,legacy.len() as u32,1]{forged.extend_from_slice(&n.to_le_bytes());}
        forged.push(bad.dimension);for n in [hp.x,hp.y,hp.z]{forged.extend_from_slice(&n.to_le_bytes());}
        for slot in bad.tail{write_slot(&mut forged,slot);}forged.extend_from_slice(&legacy);forged.extend_from_slice(&crc32(&forged).to_le_bytes());
        assert!(profile::open(&forged,&items).is_err());
        tech.kinetic.nodes.get_mut(&hp).unwrap().store_hopper_slots_qa([None,None,None,None,Some(trim)]);
        assert!(serialize(&w,&tech).is_err());assert_eq!(tech.kinetic.nodes[&hp].hopper_slots_qa()[4],Some(trim));
        tech.kinetic.nodes.get_mut(&hp).unwrap().store_hopper_slots_qa([None;5]);
        let mut farm=FarmState::default();let mut inv=PrivateInventory::default();inv.slots[0]=Some(trim);farm.inventories.insert(1,inv);w.villager_farm=Some(farm);
        assert!(serialize(&w,&tech).is_err());assert_eq!(w.villager_farm.as_ref().unwrap().inventories[&1].slots[0],Some(trim));
        println!("TRIM_OPTIONAL_SCOPE_CHAIN_OK outer37=1 inner36=1 cts1={} cam1={} trim114=1 bare_trim_refused=1 tail_refused=3 farm_refused=1",
            cfg!(feature="qa-cidade-ancestral") as u8,cfg!(feature="qa-camaras") as u8);
    }
    #[cfg(all(feature="qa-camaras",feature="qa-cidade-ancestral"))]
    #[test]
    fn trim_qa_weapon_high_bits_and_passo_velado_remain_disjoint() {
        use crate::enchant::Enchantment;
        let items=ItemRegistry::new();let mut mace=ItemStack::new(&items,crate::camara_desafio::MACA,1);
        mace.enchants.set(Enchantment::Densidade,5);mace.enchants.set(Enchantment::Ruptura,4);mace.enchants.set(Enchantment::Ventania,3);
        let mut raw=Vec::new();write_slot(&mut raw,Some(mace));assert_ne!(raw[8],0);
        assert_eq!(Reader{data:&raw,at:0}.slot(5).unwrap(),Some(mace));
        let mut armor=ItemStack::new(&items,crate::item::ITEM_IRON_LEGGINGS,1);armor.trim=crate::ferraria::Trim::new(2,4);
        armor.enchants.set(Enchantment::Protection,4);armor.enchants.set(Enchantment::PassoVelado,3);
        let mut raw=Vec::new();write_slot(&mut raw,Some(armor));assert_eq!(raw[8],armor.trim.unwrap().code());
        assert_eq!(Reader{data:&raw,at:0}.slot(5).unwrap(),Some(armor));
        let world=World::new(231);let eye=Vec3::new(7.5,151.,8.5);let mut s=SurvivalState::new();
        s.inventory.slots[0]=Some(armor);let p=PlayerSave::new(eye,0.,0.,eye,s);
        let e=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        assert!(validate_live(Some(&p),&world,&e,&[],&items).is_ok());
        let mut forbidden=p.clone();forbidden.survival.inventory.slots[0].as_mut().unwrap().enchants.set(Enchantment::Densidade,1);
        assert!(validate_live(Some(&forbidden),&world,&e,&[],&items).is_err());
    }

}
