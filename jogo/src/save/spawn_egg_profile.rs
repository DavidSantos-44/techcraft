//! SEG1 owns the actual selected egg stacks and native farm identities in a
//! signed QA room. Inner slot and FAR5 bytes remain native; outer witness is
//! exact sorted canonical slot bytes plus selected farm records, not counts
//! alone. The scene path is authenticated separately by the App.
use super::*;
use crate::farm_save::{FarmExtra,FarmRecord};
pub(crate) const VERSION:u32=u32::from_le_bytes(*b"SEG1");
pub(crate) const SEED:u64=98765;
const FOOT:&[u8;4]=b"SEGF";
const MAX_STACKS:usize=4096;
const MAX_PAYLOAD:usize=2*1024*1024;
fn err()->SaveError{SaveError::CorruptChunk}
fn egg(s:ItemStack)->bool{crate::spawn_egg::by_item(s.item).is_some()}
fn selected(r:&FarmRecord)->bool{
    #[cfg(feature="qa-spawn-egg-goat-native")] if matches!(r.extra,Some(FarmExtra::GoatSource{..})){return true;}
    #[cfg(feature="qa-mooshroom-egg-stew")] if matches!(r.extra,Some(FarmExtra::MooshroomEggStew{..})){return true;}
    matches!(r.extra,Some(FarmExtra::SpawnEgg|FarmExtra::SpawnEggRabbit{..}))
}
pub(super) fn collect_dim(w:&World,slots:&VanillaSavedSlots<'_>,tech:Option<&TechState>,mobs:&[Mob],end:Option<&EndgameState>,out:&mut Vec<ItemStack>,accept:fn(ItemStack)->bool){
    dimension_component_claims(w,slots,tech,None,out,accept,true);
    for &(_,s) in &w.dispensers.orphaned{push_component_claim(out,Some(s),accept);}
    for stand in w.armor_stands(){for &s in &stand.armor{push_component_claim(out,s,accept);}}
    for row in w.wolf_records(){push_component_claim(out,row.armor,accept);}
    for row in w.farm_records(){match row.extra{
        Some(FarmExtra::Allay{given,carry})=>{push_component_claim(out,given,accept);push_component_claim(out,carry,accept);}
        Some(FarmExtra::Fox{held,..})=>push_component_claim(out,held,accept),
        _=>{}
    }}
    if let Some(farm)=&w.villager_farm{for inv in farm.inventories.values(){for &s in &inv.slots{push_component_claim(out,s,accept);}}}
    for m in mobs{for s in [m.allay_given(),m.allay_carry(),m.fox_held(),m.wolf_armor()]{push_component_claim(out,s,accept);}}
    if let Some(end)=end{for p in &end.projectiles{push_component_claim(out,p.arrow_pickup,accept);}}
    #[cfg(feature="experimental-jukebox")]
    for r in w.jukeboxes.occupied.values(){push_component_claim(out,Some(r.stack),accept);}
    #[cfg(feature="qa-equine-cargo-profile")]
    for r in w.equine_archive(){if let Some(cargo)=r.cargo.as_ref(){for &s in cargo.iter(){push_component_claim(out,s,accept);}}}
}
fn live_dim(w:&World,e:&SaveExtras<'_>,out:&mut Vec<ItemStack>){
    collect_dim(w,&VanillaSavedSlots::from(e),e.tech,e.village.as_ref().map_or(&[],|v|v.mobs),e.endgame,out,egg);
}
fn loaded_dim(w:&World,slots:VanillaSavedSlots<'_>,t:&TechState,mobs:&[Mob],end:&EndgameState,out:&mut Vec<ItemStack>){
    collect_dim(w,&slots,Some(t),mobs,Some(end),out,egg);
}
pub(super) fn rows(w:&World)->Vec<FarmRecord>{w.farm_records().into_iter().filter(selected).collect()}
pub(super) fn stack_bytes(claims:&[ItemStack])->Result<Vec<u8>,SaveError>{
    if claims.len()>MAX_STACKS{return Err(err())}
    let registry=ItemRegistry::new();
    let mut rows=Vec::with_capacity(claims.len());
    for &s in claims{
        if !crate::item::persistable_stack(s,&registry){return Err(err())}
        let mut b=Vec::new();write_slot(&mut b,Some(s));if b.len()>u16::MAX as usize{return Err(err())}
        rows.push(b);
    }
    rows.sort_unstable();let mut bytes=Vec::new();bytes.extend((rows.len()as u32).to_le_bytes());
    for b in rows{bytes.extend((b.len()as u16).to_le_bytes());bytes.extend(b);}
    Ok(bytes)
}
fn witness(items:&[ItemStack],rows:&[FarmRecord])->Result<Vec<u8>,SaveError>{
    let mut bytes=stack_bytes(items)?;
    let farms=crate::farm_save::encode(rows).map_err(|_|err())?;
    bytes.extend((farms.len()as u32).to_le_bytes());bytes.extend(farms);
    if bytes.len()>MAX_PAYLOAD{return Err(err())}Ok(bytes)
}
fn live(player:Option<&PlayerSave>,w:&World,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->(Vec<ItemStack>,Vec<FarmRecord>,bool){
    let mut items=Vec::new();if let Some(p)=player{collect_survival_component_claims(&p.survival,&mut items,egg);}
    live_dim(w,e,&mut items);let native=rows(w);
    let mut foreign=false;for (other,ex) in others{let mut i=Vec::new();live_dim(other,ex,&mut i);foreign|=!i.is_empty()||!rows(other).is_empty();}
    (items,native,foreign)
}
fn loaded(g:&SaveGame)->(Vec<ItemStack>,Vec<FarmRecord>,bool){
    let mut items=Vec::new();if let Some(p)=g.player.as_ref(){collect_survival_component_claims(&p.survival,&mut items,egg);}
    let slots=VanillaSavedSlots{furnaces:&g.furnaces,chests:&g.chests,enchanting:&g.enchanting,anvils:&g.anvils,brewing:Some(&g.brewing)};
    loaded_dim(&g.world,slots,&g.tech,&g.village_mobs,&g.endgame,&mut items);
    let native=rows(&g.world);let mut foreign=false;
    for d in &g.others{let mut i=Vec::new();let slots=VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)};
        loaded_dim(&d.world,slots,&d.tech,&d.village_mobs,&d.endgame,&mut i);foreign|=!i.is_empty()||!rows(&d.world).is_empty();}
    (items,native,foreign)
}

/// One pending-stock fixture is deliberately much narrower than SEG1.
/// Reuse the existing holder collector but refuse unknown aggregate or
/// nested carriers rather than admitting a partial inventory witness.
#[cfg(feature="qa-normal-egg-pending-stock")]
pub(super) fn pending_tech_empty(t:&TechState)->bool{
    t.machines.is_empty()&&t.conduits.is_empty()&&t.digital.drives.is_empty()&&t.digital.interfaces.is_empty()
        &&t.digital.cpus.is_empty()&&t.digital.terminals.is_empty()&&t.kinetic.nodes.is_empty()
}
#[cfg(feature="qa-normal-egg-pending-stock")]
pub(super) fn pending_world_empty(w:&World)->bool{
    if !w.farm_records().is_empty()||!w.drop_records().is_empty()||!w.horse_records().is_empty()
        ||!w.wolf_records().is_empty()||!w.armadillo_records().is_empty()||!w.witch_records().is_empty()
        ||!w.squid_records().is_empty()||!w.slime_records().is_empty()||!w.husk_records().is_empty()
        ||!w.cave_spider_records().is_empty()||!w.stray_records().is_empty()
        ||!w.boat_records().is_empty()||!w.cart_records().is_empty()||!w.cod_records().is_empty()||!w.campfire_records().is_empty()
        ||!w.item_frames().is_empty()||!w.armor_stands().is_empty()||!w.dispensers.inventories.is_empty()
        ||!w.dispensers.orphaned.is_empty()||!w.bees.hives.is_empty()||!w.bees.bees.is_empty()
        ||w.villager_farm.is_some()||w.villager_breed.is_some()||!w.cerco.membros.is_empty()||!w.cerco.moradores_mansao.is_empty(){return false}
    #[cfg(feature="qa-hut-cat-native")] if !w.hut_cat_records().is_empty(){return false}
    #[cfg(feature="qa-endermite-ordinary")] if !w.ordinary_endermite_records().is_empty(){return false}
    #[cfg(feature="qa-ocelot-profile")] if !w.ocelot_records().is_empty(){return false}
    #[cfg(feature="qa-parrot-archive")] if !w.parrot_records().is_empty(){return false}
    #[cfg(feature="qa-equine-cargo-profile")] if !w.equine_archive().is_empty(){return false}
    #[cfg(feature="qa-skeleton-trap-profile")] if !w.skeleton_trap_archive().is_empty(){return false}
    #[cfg(feature="qa-skeleton-trap-gear-profile")] if !w.skeleton_gear_archive().is_empty(){return false}
    #[cfg(feature="qa-armadillo-scute-archive")] if !w.armadillo_scute_records().is_empty(){return false}
    #[cfg(feature="qa-goat-cooldown-profile")] if !w.goat_cooldowns.is_empty(){return false}
    #[cfg(feature="qa-goat-ram-memory-profile")] if !w.goat_ram_memories.is_empty(){return false}
    #[cfg(feature="qa-pearl-ordinary-archive")] if w.native_pearl_archive().is_some(){return false}
    #[cfg(feature="qa-spawn-egg-spawner-profile")] if !w.egg_spawner_clocks.is_empty(){return false}
    #[cfg(feature="qa-camaras")] if !w.camaras.salas.is_empty(){return false}
    #[cfg(feature="qa-cidade-ancestral")] if w.cidade.guardiao.is_some(){return false}
    #[cfg(feature="qa-masmorra")] if !w.masmorra.registros.is_empty()||!w.masmorra.peixes.is_empty(){return false}
    #[cfg(feature="qa-aldeia")] if w.aldeia.visita.is_some()||!w.aldeia.lhamas.is_empty(){return false}
    #[cfg(feature="qa-tridente")] if w.tridente.lancado.is_some(){return false}
    #[cfg(feature="experimental-jukebox")] if !w.jukeboxes.occupied.is_empty(){return false}
    #[cfg(any(all(test,feature="qa-chiseled-bookshelf-app"),feature="qa-chiseled-bookshelf-runtime"))] if w.qa_shelf.is_some(){return false}
    #[cfg(feature="qa-chiseled-bookshelf-multi-app")] if w.qa_shelves_multi.is_some(){return false}
    #[cfg(any(all(test,feature="qa-composter-app"),feature="qa-composter-runtime"))] if w.qa_composter.is_some(){return false}
    true
}
#[cfg(feature="qa-normal-egg-pending-stock")]

#[cfg(feature="qa-normal-egg-pending-stock")]
fn exact_pending_live(p:Option<&PlayerSave>,w:&World,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],instance:u128)->bool{
    let Some(p)=p else{return false};let s=&p.survival;
    let expected=ItemStack::new(&ItemRegistry::new(),crate::spawn_egg::COW,1);
    if s.mode!=GameMode::Survival||s.is_dead()||s.inventory.slots[0]!=Some(expected)||s.inventory.slots[1..].iter().any(Option::is_some)
        ||s.offhand().is_some()||s.armor.iter().any(Option::is_some)||s.ender_storage().is_some()||s.hive_bundles.has_archive()
        ||w.dimension!=Dimension::Overworld||others.len()!=2{return false}
    let Ok((rows,anchor,used))=crate::farm_save::decode_normal(w.farm_archive())else{return false};
    if !rows.is_empty()||anchor!=Some(instance)||used!=w.farm_archive().len(){return false}
    let mut dims=std::collections::BTreeSet::new();let mut all=Vec::new();
    collect_survival_component_claims(s,&mut all,|_|true);
    for (w,e) in std::iter::once((w,e)).chain(others.iter().copied()){
        if !dims.insert(w.dimension.id())||!pending_world_empty(w)
            ||e.tech.is_some_and(|t|!pending_tech_empty(t))||e.village.as_ref().is_some_and(|v|!v.mobs.is_empty())
            ||!e.chests.is_empty()||!e.furnaces.is_empty()||!e.enchanting.is_empty()||!e.anvils.is_empty()
            ||e.brewing.is_some_and(|b|!b.is_empty())||e.endgame.is_some_and(|end|!end.projectiles.is_empty()){return false}
        collect_dim(w,&VanillaSavedSlots::from(e),e.tech,e.village.as_ref().map_or(&[],|v|v.mobs),e.endgame,&mut all,|_|true);
    }
    all==[expected]
}

#[cfg(feature="qa-normal-egg-pending-stock")]
pub(super) fn exact_pending_stock(g:&SaveGame,expected:ItemStack)->bool{
    let Some(p)=&g.player else{return false};let s=&p.survival;
    let canonical=ItemStack::new(&ItemRegistry::new(),crate::spawn_egg::COW,1);
    if expected!=canonical||g.dimension!=Dimension::Overworld||s.mode!=GameMode::Survival||s.is_dead()||s.inventory.slots[0]!=Some(canonical)
        ||s.inventory.slots[1..].iter().any(Option::is_some)||s.offhand().is_some()
        ||s.armor.iter().any(Option::is_some)||s.ender_storage().is_some()
        ||s.hive_bundles.has_archive()||g.ecossistema.is_some(){return false}
    let (eggs,signed,foreign)=loaded(g);
    if eggs!=[canonical]||!signed.is_empty()||foreign{return false}
    let mut all=Vec::new();collect_survival_component_claims(s,&mut all,|_|true);
    if !pending_tech_empty(&g.tech)||!pending_world_empty(&g.world)||!g.village_mobs.is_empty()
        ||!g.chests.is_empty()||!g.furnaces.is_empty()||!g.enchanting.is_empty()||!g.anvils.is_empty()||!g.brewing.is_empty()
        ||!g.endgame.projectiles.is_empty(){return false}
    let slots=VanillaSavedSlots{furnaces:&g.furnaces,chests:&g.chests,enchanting:&g.enchanting,anvils:&g.anvils,brewing:Some(&g.brewing)};
    collect_dim(&g.world,&slots,Some(&g.tech),&g.village_mobs,Some(&g.endgame),&mut all,|_|true);
    for d in &g.others{
        if !pending_tech_empty(&d.tech)||!pending_world_empty(&d.world)||!d.village_mobs.is_empty()
            ||!d.chests.is_empty()||!d.furnaces.is_empty()||!d.enchanting.is_empty()||!d.anvils.is_empty()||!d.brewing.is_empty()
            ||!d.endgame.projectiles.is_empty(){return false}
        let slots=VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)};
        collect_dim(&d.world,&slots,Some(&d.tech),&d.village_mobs,Some(&d.endgame),&mut all,|_|true);
    }
    all==[canonical]
}

pub(super) fn has_claims(g:&SaveGame)->bool{let(i,r,f)=loaded(g);f||!i.is_empty()||!r.is_empty()}
fn scope(g:&SaveGame)->bool{g.base_seed==SEED&&g.dimension==Dimension::Overworld&&g.world.seed==SEED}
pub(super) fn wrap(mut base:Vec<u8>,w:&World,p:Option<&PlayerSave>,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],packed:bool)->Vec<u8>{
    if base.is_empty(){return base}
    #[cfg(feature="qa-normal-egg-holder-schema")]
    if let Some(ok)=super::normal_egg_profile::holder::inner_write(p,w,e,others,packed){return if ok{base}else{Vec::new()};}
    let(items,native,foreign)=live(p,w,e,others);
    #[cfg(feature="qa-normal-egg-pending-stock")]
    if let Some(instance)=super::normal_egg_profile::pending_write_instance(){
        return if exact_pending_live(p,w,e,others,instance){base}else{Vec::new()}
    }
    if foreign{return Vec::new()}
    if items.is_empty()&&native.is_empty(){return base}
    if packed||w.seed!=SEED||w.dimension!=Dimension::Overworld{return Vec::new()}
    let Ok(payload)=witness(&items,&native)else{return Vec::new()};
    let Some(inner)=save_version_of(&base).filter(|&v|v!=VERSION&&supported_disk_version(v))else{return Vec::new()};
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len()as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    if game_from_bytes(&base).is_err(){return Vec::new()}base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn decoding_inner()->bool{READING.with(|c|c.get())}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if decoding_inner()||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err())}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err())}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>MAX_PAYLOAD||inner==VERSION||!supported_disk_version(inner){return Err(err())}
    let start=f.checked_sub(n).filter(|&v|v>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|c|c.set(false));}}
    READING.with(|c|c.set(true));let _reset=Reset;
    let mut game=game_from_bytes(&base)?;if !scope(&game){return Err(err())}
    let(items,native,foreign)=loaded(&game);
    if foreign||(items.is_empty()&&native.is_empty())||witness(&items,&native)?.as_slice()!=&bytes[start..f]{return Err(err())}
    game.versao=VERSION;Ok(game)
}
#[cfg(feature="qa-ocelot-egg-native")]
pub(crate) fn ocelot_id(id:u64,counter:u64)->bool{
    let Some(d)=id.checked_sub(0x0000_6800_0000_0001)else{return false};d>0&&d&1==0&&d/2<=counter&&d/2<(1u64<<45)
}
#[cfg(feature="qa-ocelot-egg-native")]
pub(crate) fn ocelot_claims_valid(g:&SaveGame)->bool{
    g.base_seed==SEED&&g.dimension==Dimension::Overworld&&g.world.seed==SEED
        &&g.player.as_ref().is_some_and(|p|g.world.ocelot_records().iter().all(|r|ocelot_id(r.body.id,p.survival.use_counter)))
        &&g.others.iter().all(|d|d.world.ocelot_records().is_empty())
        &&{#[cfg(feature="qa-ocelot-breed-profile")] {!g.world.ocelot_lifecycles().iter().next().is_some()&&g.others.iter().all(|d|d.world.ocelot_lifecycles().is_empty())} #[cfg(not(feature="qa-ocelot-breed-profile"))] {true}}
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{spawn_egg,item::ItemRegistry,math::Vec3,mobs::{Mob,MobKind},drops::DroppedItem};
    fn inner(sealed:&[u8])->Vec<u8>{
        let f=sealed.len()-16;let n=u32::from_le_bytes(sealed[f..f+4].try_into().unwrap())as usize;
        let mut base=sealed[..f-n].to_vec();base[4..8].copy_from_slice(&sealed[f+4..f+8]);base.extend(crc32(&base).to_le_bytes());base
    }

    #[cfg(feature="qa-mooshroom-egg-stew")]
    #[test]fn mooshroom_egg_stew_exact_only_native_claim(){
        use crate::{farm_save::FarmExtra,alchemy::EffectKind};
        let reg=ItemRegistry::new();let mut w=World::new(SEED);let pos=Vec3::new(5.5,150.,5.5);
        let mut p=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
        p.survival.inventory.slots[0]=Some(ItemStack::new(&reg,crate::vela_corda::flower_item(6),1));
        let id=0x0000_6800_0000_0003u64;
        let mut m=Mob::new(MobKind::MooshroomBrown,pos,id);assert!(m.mark_egg_spawned());m.farm_kept=true;
        assert!(!crate::mooshroom_stew_native::feed_mob(&mut m,&mut p.survival,&reg));
        assert!(crate::mooshroom_stew_native::feed_signed_egg_mob(&mut m,&mut p.survival,&reg));
        assert!(p.survival.inventory.held().is_none());
        let item=m.mooshroom_stew.unwrap();assert_eq!(crate::vela_corda::stew_effect(item).unwrap().0,EffectKind::Regeneration);
        let rows=crate::farm_save::snapshot(&[m],0);assert!(matches!(rows[0].extra,Some(FarmExtra::MooshroomEggStew{item:i}) if i==item));
        assert!(!p.survival.inventory.slots.iter().flatten().any(|s|egg(*s)));
        w.set_farm_records(&rows).unwrap();
        let bytes=game_to_bytes(&w,Some(&p),&HashMap::new());assert_eq!(save_version_of(&bytes),Some(VERSION));
        let cold=game_from_bytes(&bytes).unwrap();assert_eq!(cold.world.farm_records(),rows);
        let mut bodies=vec![];crate::farm_save::restore(&mut bodies,&cold.world.farm_records(),0);
        assert_eq!(bodies.len(),1);assert_eq!(bodies[0].id,id);assert!(bodies[0].egg_spawned());assert_eq!(bodies[0].mooshroom_stew,Some(item));
        let clean=inner(&bytes);assert!(game_from_bytes(&clean).is_err());
        let mut foreign=World::new(SEED+1);foreign.set_farm_records(&rows).unwrap();
        assert!(game_to_bytes(&foreign,Some(&p),&HashMap::new()).is_empty());
        if let Some(path)=std::env::var_os("TECHCRAFT_MOOSHROOM_EGG_STEW_WITNESS"){std::fs::write(path,&bytes).unwrap();}
        println!("MOOSHROOM_EGG_STEW_PROFILE_OK only_egg_body_claim=1 old_ordinary_egg_feed_refused=1 typed_FAR6=1 exact_SEG1=1 cold_origin=1 stripped_refused=1 foreign_refused=1");
    }
    #[cfg(not(feature="qa-mooshroom-egg-stew"))]
    #[test]fn mooshroom_egg_stew_old_reader_refuses_exact_carrier(){
        let Some(path)=std::env::var_os("TECHCRAFT_MOOSHROOM_EGG_STEW_WITNESS")else{return;};
        let bytes=std::fs::read(path).unwrap();assert!(game_from_bytes(&bytes).is_err());
        assert!(game_from_bytes(&inner(&bytes)).is_err());
        println!("MOOSHROOM_EGG_STEW_OLD_READER_OK exact_outer=1 stripped_native=1");
    }
    #[test]fn spawn_egg_profile_actual_stack_and_native_rows_cold_scope(){
        let reg=ItemRegistry::new();let mut w=World::new(SEED);let pos=Vec3::new(5.5,150.,5.5);let mut p=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
        p.survival.inventory.slots[0]=Some(ItemStack::new(&reg,spawn_egg::COW,3));
        p.survival.inventory.slots[1]=Some(ItemStack::new(&reg,spawn_egg::SHEEP,2));
        w.set_drop_records(&[DroppedItem::new(ItemStack::new(&reg,spawn_egg::PIG,1),pos,Vec3::ZERO)],&reg).unwrap();
        let mut mob=Mob::new(MobKind::Cow,pos,51);assert!(mob.mark_egg_spawned());mob.farm_kept=true;
        let farm=crate::farm_save::snapshot(&[mob],0);w.set_farm_records(&farm).unwrap();
        let bytes=game_to_bytes(&w,Some(&p),&HashMap::new());assert_eq!(save_version_of(&bytes),Some(VERSION));
        let cold=game_from_bytes(&bytes).unwrap();assert_eq!(cold.world.farm_records(),farm);assert_eq!(cold.player.unwrap().survival.inventory.slots,p.survival.inventory.slots);
        assert!(game_from_bytes(&inner(&bytes)).is_err());
        let mut tampered=bytes.clone();let f=tampered.len()-16;let n=u32::from_le_bytes(tampered[f..f+4].try_into().unwrap())as usize;let start=f-n;tampered[start]^=1;
        let end=tampered.len()-4;let crc=crc32(&tampered[..end]);tampered[end..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&tampered).is_err());
        let foreign=World::new(SEED+1);assert!(game_to_bytes(&foreign,Some(&p),&HashMap::new()).is_empty());
        let bare=game_to_bytes(&World::new(SEED),None,&HashMap::new());assert_ne!(save_version_of(&bare),Some(VERSION));
        assert!(!super::super::shulker_optional_qa_stack_supported(ItemStack::new(&reg,spawn_egg::SHEEP,1)));
        if let Some(path)=std::env::var_os("TECHCRAFT_SEG1_WITNESS"){std::fs::write(path,&bytes).unwrap();}
        println!("SPAWN_EGG_PROFILE_OK actual_stacks=3 native_row=1 exact_cold=1 stripped_refused=1 tampered_refused=1 foreign_seed_refused=1 shulker_refused=1 legacy_unchanged=1");
    }
}

#[cfg(feature="qa-parrot-egg-native")]
pub(crate) fn parrot_id(id:u64,counter:u64)->bool{
    let Some(d)=id.checked_sub(0x0000_6800_0000_0001)else{return false};d>0&&d&1==0&&d/2<=counter&&d/2<(1u64<<45)
}
#[cfg(feature="qa-parrot-egg-native")]
pub(crate) fn parrot_claims_valid(g:&SaveGame)->bool{
    g.base_seed==SEED&&g.dimension==Dimension::Overworld&&g.world.seed==SEED
        &&g.player.as_ref().is_some_and(|p|g.world.parrot_records().iter().all(|r|parrot_id(r.body.id,p.survival.use_counter)))
        &&g.others.iter().all(|d|d.world.parrot_records().is_empty())
        &&{#[cfg(feature="qa-parrot-shoulder-profile")] {g.player.as_ref().is_some_and(|p|p.parrot_shoulders.slots.iter().all(Option::is_none))} #[cfg(not(feature="qa-parrot-shoulder-profile"))] {true}}
}
 
#[cfg(all(test,feature="qa-general79-composite",feature="qa-mooshroom-stew-app",not(feature="qa-mooshroom-egg-stew")))]
#[test]
fn g80_bovine_composite_older_reader_exact_witness(){
    let Some(dir)=std::env::var_os("TECHCRAFT_G80_BOVINE_WITNESS")else{return;};
    let dir=std::path::PathBuf::from(dir);
    let before=std::fs::read(dir.join("g80-before-native-stew.dvxl")).unwrap();
    let positive=std::fs::read(dir.join("g80-pending-native-stew.dvxl")).unwrap();
    assert_eq!(super::save_version_of(&before),Some(super::mycelium_profile::VERSION));
    assert_eq!(super::save_version_of(&positive),Some(super::mycelium_profile::VERSION));
    assert!(super::game_from_bytes(&before).is_ok());
    assert!(super::game_from_bytes(&positive).is_err());
    println!("G80_BOVINE_COMPOSITE_OLD_READER_OK actual_before_accept=1 native_pending_refused=1");
}
