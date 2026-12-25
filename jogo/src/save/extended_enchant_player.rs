//! XEN1 player-only authenticated native extension. Exact old DVXL
//! payload, then canonical slot-bound Mending claims and whole CRC.
//! No world/chest/ground claims admitted yet; ordinary preflight rejects
//! them rather than silently losing metadata. No gameplay minting.
use super::*;
use crate::{extended_enchant::{ExtendedEnchantments,ExtendedKind},item::{ItemRegistry,ITEM_ENCHANTED_BOOK}};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"XEN1");
const CAP:u8=68; // 36 inventory + 4 armor + offhand + 27 ender
const HEADER:usize=4+4+4+1+64;
const ROW:usize=1+8+64;
#[derive(Clone,Debug)]
pub(super) struct Claim{key:u8,extra:ExtendedEnchantments,core:[u8;64]}
fn slots(s:&crate::survival::SurvivalState,key:u8)->Option<ItemStack>{
    match key{
        0..=35=>s.inventory.slots[key as usize],
        36..=39=>s.armor[(key-36)as usize],
        40=>s.offhand(),
        41..=67=>s.ender_storage()?.slots[(key-41)as usize],
        _=>None
    }
}
fn slot_mut(s:&mut crate::survival::SurvivalState,key:u8)->Option<&mut Option<ItemStack>>{
    match key{
        0..=35=>s.inventory.slots.get_mut(key as usize),
        36..=39=>s.armor.get_mut((key-36)as usize),
        40=>Some(s.offhand_slot_mut()),
        41..=67=>s.ender_slots_native_mut()?.slots.get_mut((key-41)as usize),
        _=>None
    }
}
pub(super) fn digest(b:&[u8])->[u8;64]{crate::updater::sha256_hex(b).as_bytes().try_into().unwrap()}
pub(super) fn core_of(s:ItemStack)->ItemStack{ItemStack{enchants:s.enchants.projected_legacy(),..s}}
pub(super) fn core_digest(s:ItemStack)->[u8;64]{let mut bytes=Vec::with_capacity(40);write_slot(&mut bytes,Some(s));digest(&bytes)}
pub(super) fn valid(s:ItemStack,r:&ItemRegistry)->bool{
    let extra=s.enchants.extended();
    if extra.get(ExtendedKind::Mending)!=1||s.count!=1{return false;}
    if extra.levels().count()!=1{
        #[cfg(not(feature="qa-mending-native-rod-save"))]
        return false;
        #[cfg(feature="qa-mending-native-rod-save")]
        if !native_rod_valid(s,r){return false;}
    }
    let core=core_of(s);
    if !crate::item::persistable_stack(core,r)||s.shulker_box.is_some()||s.hive_payload.is_some()||s.fish_bucket_health.is_some(){return false;}
    if s.item==ITEM_ENCHANTED_BOOK{return s.durability.is_none();}
    r.get(s.item).and_then(crate::item::ItemDef::max_durability).is_some_and(|max|s.durability.is_some_and(|d|d>0&&d<=max))
}
#[cfg(feature="qa-mending-native-rod-save")]
pub(super) fn native_rod_valid(s:ItemStack,r:&ItemRegistry)->bool{
    use crate::{enchant::Enchantment,item::ITEM_FISHING_ROD};
    let extra=s.enchants.extended();
    if s.item!=ITEM_FISHING_ROD||s.count!=1||extra.get(ExtendedKind::Mending)!=1
        ||extra.levels().any(|(k,_)|!matches!(k,ExtendedKind::Mending|ExtendedKind::LuckOfTheSea|ExtendedKind::Lure))
        ||s.enchants.iter().any(|(e,_)|e!=Enchantment::Unbreaking)||s.trim.is_some()
        ||s.shulker_box.is_some()||s.hive_payload.is_some()||s.fish_bucket_health.is_some()
        ||r.get(s.item).and_then(crate::item::ItemDef::max_durability)!=Some(64)
        ||s.durability.is_none_or(|d|d==0||d>64){return false;}
    // The native carrier is the only source of Luck/Lure; ICM1 stays
    // a separate historical format. An additional old component is invalid.
    crate::item::persistable_stack(core_of(s),r)
}
pub(super) fn has_player_claims(p:&PlayerSave)->bool{
    (0..CAP).any(|key|slots(&p.survival,key).is_some_and(|s|!s.enchants.extended().is_empty()))
}
pub(super) fn project(p:&PlayerSave)->Result<(PlayerSave,Vec<Claim>),SaveError>{
    let r=ItemRegistry::new();let mut clone=p.clone();let mut rows=Vec::new();
    for key in 0..CAP{
        let Some(s)=slots(&p.survival,key)else{continue;};
        let extra=s.enchants.extended();if extra.is_empty(){continue;}
        if !valid(s,&r){return Err(SaveError::CorruptChunk);}
        let core=core_of(s);rows.push(Claim{key,extra,core:core_digest(core)});
        *slot_mut(&mut clone.survival,key).ok_or(SaveError::CorruptChunk)?=Some(core);
    }
    Ok((clone,rows))
}
pub(super) fn wrap(inner:Vec<u8>,rows:&[Claim])->Result<Vec<u8>,SaveError>{
    if inner.is_empty()||save_version_of(&inner).is_none_or(|v|v==VERSION){return Err(SaveError::CorruptChunk);}
    if rows.is_empty(){return Ok(inner);}
    if rows.len()>CAP as usize||rows.windows(2).any(|v|v[0].key>=v[1].key){return Err(SaveError::CorruptChunk);}
    let size=u32::try_from(inner.len()).map_err(|_|SaveError::CorruptChunk)?;
    let hash=digest(&inner);let mut out=Vec::with_capacity(HEADER+inner.len()+rows.len()*ROW+4);
    out.extend_from_slice(MAGIC);out.extend_from_slice(&VERSION.to_le_bytes());out.extend_from_slice(&size.to_le_bytes());out.push(rows.len()as u8);out.extend_from_slice(&hash);
    out.extend_from_slice(&inner);
    for row in rows{out.push(row.key);out.extend_from_slice(&row.extra.encode());out.extend_from_slice(&row.core);}
    out.extend_from_slice(&crc32(&out).to_le_bytes());Ok(out)
}
pub(super) fn open(data:&[u8])->Result<SaveGame,SaveError>{
    if data.len()<HEADER+ROW+4||save_version_of(data)!=Some(VERSION){return Err(SaveError::CorruptChunk);}
    let end=data.len()-4;if crc32(&data[..end]).to_le_bytes()!=data[end..]{return Err(SaveError::ChecksumMismatch);}
    let len=u32::from_le_bytes(data[8..12].try_into().unwrap())as usize;let count=data[12]as usize;
    if count==0||count>CAP as usize{return Err(SaveError::CorruptChunk);}
    let inner_end=HEADER.checked_add(len).ok_or(SaveError::CorruptChunk)?;
    if inner_end.checked_add(count*ROW)!=Some(end){return Err(SaveError::CorruptChunk);}
    let inner=&data[HEADER..inner_end];
    if save_version_of(inner).is_none_or(|v|v==VERSION)||digest(inner)!=data[13..HEADER]{return Err(SaveError::CorruptChunk);}
    let mut game=game_from_bytes(inner)?;let p=game.player.as_mut().ok_or(SaveError::CorruptChunk)?;
    let r=ItemRegistry::new();let mut last=None;
    for row in data[inner_end..end].chunks_exact(ROW){
        let key=row[0];if key>=CAP||last.is_some_and(|v|v>=key){return Err(SaveError::CorruptChunk);}last=Some(key);
        let extra=ExtendedEnchantments::decode(row[1..9].try_into().unwrap()).ok_or(SaveError::CorruptChunk)?;
        let core=slots(&p.survival,key).ok_or(SaveError::CorruptChunk)?;
        if !core.enchants.extended().is_empty()||!crate::item::persistable_stack(core,&r)||core_digest(core)!=row[9..ROW]{return Err(SaveError::CorruptChunk);}
        let enchants=core.enchants.restore_extended(extra).ok_or(SaveError::CorruptChunk)?;
        let stack=ItemStack{enchants,..core};if !valid(stack,&r){return Err(SaveError::CorruptChunk);}
        *slot_mut(&mut p.survival,key).ok_or(SaveError::CorruptChunk)?=Some(stack);
    }
    game.versao=VERSION;Ok(game)
}

#[cfg(test)]
fn fixture(r:&ItemRegistry,id:ItemId)->ItemStack{
    let mut s=ItemStack::new(r,id,1);let mut e=ExtendedEnchantments::EMPTY;assert!(e.set(ExtendedKind::Mending,1));
    s.enchants.set_extended_fixture(e);s
}
#[cfg(test)]
#[test]
fn extended_enchant_player_save_native_slots_strict_and_world_refusal(){
    use crate::item::{ITEM_DIAMOND_PICKAXE,ITEM_IRON_BOOTS,ITEM_IRON_LEGGINGS,ITEM_ENCHANTED_BOOK};
    let r=ItemRegistry::new();let mut state=crate::survival::SurvivalState::new();
    let mut pick=fixture(&r,ITEM_DIAMOND_PICKAXE);pick.enchants.set(crate::enchant::Enchantment::Efficiency,3);pick.durability=Some(700);
    let boots=fixture(&r,ITEM_IRON_BOOTS);let legs=fixture(&r,ITEM_IRON_LEGGINGS);let book=fixture(&r,ITEM_ENCHANTED_BOOK);
    state.inventory.slots[3]=Some(pick);state.armor[2]=Some(legs);*state.offhand_slot_mut()=Some(boots);
    state.replace_ender_slot(5,Some(core_of(book)),&r).unwrap();state.ender_slots_native_mut().unwrap().slots[5]=Some(book);
    let pos=Vec3::new(5.5,150.,8.5);let player=PlayerSave::new(pos,0.,0.,pos,state);
    let mut world=World::new(73);
    let (projected,rows)=project(&player).unwrap();assert_eq!(rows.iter().map(|r|r.key).collect::<Vec<_>>(),[3,38,40,46]);
    assert!(!has_player_claims(&projected));
    let legacy=game_to_bytes(&world,Some(&projected),&HashMap::new());
    let bytes=game_to_bytes(&world,Some(&player),&HashMap::new());assert_eq!(save_version_of(&bytes),Some(VERSION));
    assert_eq!(&bytes[HEADER..HEADER+legacy.len()],legacy.as_slice());
    let restored=game_from_bytes(&bytes).unwrap();assert_eq!(restored.player.unwrap(),player);
    let first=HEADER+legacy.len();
    for case in 0..6{
        let mut bad=bytes.clone();
        match case{
            0=>bad[13]^=1, // inner SHA, outer CRC corrected
            1=>bad[first]=CAP, // out-of-range location
            2=>bad[first+ROW]=bad[first], // duplicate key
            3=>bad[first+8]|=0x80, // reserved high bit
            4=>bad[first+9]^=1, // wrong core fingerprint
            _=>{let mut extra=ExtendedEnchantments::EMPTY;extra.set(ExtendedKind::Power,1);bad[first+1..first+9].copy_from_slice(&extra.encode());}
        }
        let n=bad.len()-4;let crc=crc32(&bad[..n]).to_le_bytes();bad[n..].copy_from_slice(&crc);
        assert!(game_from_bytes(&bad).is_err(),"forgery {case}");
    }
    let at=IVec3::new(4,150,8);world.set_block_quiet(at,crate::block::CHEST);
    let mut c=ChestState::new();c.slots[0]=Some(book);let ch=HashMap::from([(at,c)]);
    let(f,b,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let x=SaveExtras{furnaces:&f,chests:&ch,button_timers:&b,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    #[cfg(not(feature="qa-extended-enchant-container-save"))]
    assert!(game_to_bytes_extras(&world,Some(&player),&x).is_empty());
    #[cfg(feature="qa-extended-enchant-container-save")]
    {assert!(!game_to_bytes_extras(&world,Some(&player),&x).is_empty());}
    if let Some(path)=std::env::var_os("TECHCRAFT_XEN1_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("EXTENDED_ENCHANT_PLAYER_SAVE_OK slots=4 inner_exact=1 roundtrip=1 crc_valid_forgeries=6 world_claim_refused=1");
}

#[cfg(all(test,feature="qa-mending-native-rod-save"))]
#[test]
fn mending_native_rod_save_exact_combinations_and_refusals(){
    use crate::{enchant::Enchantment,item::{ITEM_FISHING_ROD,ITEM_DIAMOND_PICKAXE,ItemComponents}};
    let r=ItemRegistry::new();let mut state=crate::survival::SurvivalState::new();let mut expected=Vec::new();
    for luck in 0..=3{for lure in 0..=3{
        let mut s=fixture(&r,ITEM_FISHING_ROD);let mut e=s.enchants.extended();e.set(ExtendedKind::LuckOfTheSea,luck);e.set(ExtendedKind::Lure,lure);
        s.enchants.set_extended_fixture(e);s.enchants.set(Enchantment::Unbreaking,3);s.durability=Some(1+4*luck as u16+lure as u16);
        assert!(native_rod_valid(s,&r)&&valid(s,&r));assert!(!crate::item::persistable_stack(s,&r));
        state.inventory.slots[expected.len()]=Some(s);expected.push(s);
    }}
    let s=*expected.last().unwrap();let pos=Vec3::new(5.5,150.,8.5);
    let player=PlayerSave::new(pos,0.,0.,pos,state);let world=World::new(73);
    let (projection,claims)=project(&player).unwrap();assert_eq!(claims.len(),16);let legacy=game_to_bytes(&world,Some(&projection),&HashMap::new());
    let bytes=game_to_bytes(&world,Some(&player),&HashMap::new());assert_eq!(save_version_of(&bytes),Some(VERSION));
    assert_eq!(&bytes[HEADER..HEADER+legacy.len()],legacy.as_slice());assert_eq!(game_from_bytes(&bytes).unwrap().player.unwrap(),player);
    let mut wrong=s;wrong.item=ITEM_DIAMOND_PICKAXE;assert!(!valid(wrong,&r));
    wrong=s;let mut e=wrong.enchants.extended();e.set(ExtendedKind::Mending,0);wrong.enchants.set_extended_fixture(e);assert!(!valid(wrong,&r));
    wrong=s;e=s.enchants.extended();e.set(ExtendedKind::VanishingCurse,1);wrong.enchants.set_extended_fixture(e);assert!(!valid(wrong,&r));
    wrong=s;wrong.enchants.set(Enchantment::Efficiency,1);assert!(!valid(wrong,&r));
    wrong=s;wrong.count=2;assert!(!valid(wrong,&r));wrong=s;wrong.durability=Some(0);assert!(!valid(wrong,&r));
    // A legacy ICM1 value cannot smuggle duplicated Luck/Lure into XEN.
    let plain=core_of(s);let old=ItemComponents::restore_rod(plain,[2,1,1,0],&r).unwrap();
    wrong=s;wrong.components=old.components;assert!(!valid(wrong,&r));
    assert!(!crate::save::native_mending_stack_valid(s,&r)); // unchanged anvil/grindstone admission
    let mut bad=bytes.clone();let first=HEADER+legacy.len();let mut e=expected[0].enchants.extended();e.set(ExtendedKind::VanishingCurse,1);
    bad[first+1..first+9].copy_from_slice(&e.encode());let n=bad.len()-4;let crc=crc32(&bad[..n]).to_le_bytes();bad[n..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err());
    if let Some(path)=std::env::var_os("TECHCRAFT_XEN_ROD_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("MENDING_NATIVE_ROD_SAVE_EXACT combinations=16 inner_exact=1 forbidden=7 crc_valid_forgery=1 old_station_guard=1");
}
#[cfg(all(test,not(feature="qa-mending-native-rod-save")))]
#[test]
fn mending_native_rod_save_old_reader_refuses_mixed(){
    if let Some(path)=std::env::var_os("TECHCRAFT_XEN_ROD_WITNESS"){
        let bytes=std::fs::read(path).unwrap();assert_eq!(save_version_of(&bytes),Some(VERSION));assert!(game_from_bytes(&bytes).is_err());
        println!("MENDING_NATIVE_ROD_SAVE_OLD_REFUSED exact_mending_reader=1");
    }
}
