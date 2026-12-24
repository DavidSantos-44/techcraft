//! Canonical Java 1.21.1 potion contents for standard supported arrows.
//! Item IDs distinguish potion contents; arbitrary command components
//! are not fabricated. The projectile state has independent, exact ticks.
use crate::{alchemy::EffectKind,item::ItemId};

pub const FIRST:u16=900;
pub const LAST_RESERVED:u16=935;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ArrowEffect{
    pub kind:EffectKind,
    pub amplifier:u8,
    pub ticks:u32,
    /// Canonical tipped item for a recoverable arrow. Stray uses a
    /// custom effect, not the potion contents of its possible loot.
    pub item:Option<ItemId>,
}
#[derive(Clone,Copy,Debug)]
pub struct ArrowDef{
    pub key:&'static str,
    pub name:&'static str,
    pub kind:EffectKind,
    pub amplifier:u8,
    /// Exact potion registry duration before arrow division (Java ticks).
    pub potion_ticks:u32,
}
use EffectKind::*;
pub const DEFS:[ArrowDef;30]=[
    ArrowDef{key:"healing",name:"flecha de cura",kind:Healing,amplifier:0,potion_ticks:1},
    ArrowDef{key:"strong_healing",name:"flecha de cura ii",kind:Healing,amplifier:1,potion_ticks:1},
    ArrowDef{key:"harming",name:"flecha de dano",kind:Harming,amplifier:0,potion_ticks:1},
    ArrowDef{key:"strong_harming",name:"flecha de dano ii",kind:Harming,amplifier:1,potion_ticks:1},
    ArrowDef{key:"regeneration",name:"flecha de regeneracao",kind:Regeneration,amplifier:0,potion_ticks:900},
    ArrowDef{key:"long_regeneration",name:"flecha de regeneracao longa",kind:Regeneration,amplifier:0,potion_ticks:1800},
    ArrowDef{key:"strong_regeneration",name:"flecha de regeneracao ii",kind:Regeneration,amplifier:1,potion_ticks:450},
    ArrowDef{key:"strength",name:"flecha de forca",kind:Strength,amplifier:0,potion_ticks:3600},
    ArrowDef{key:"long_strength",name:"flecha de forca longa",kind:Strength,amplifier:0,potion_ticks:9600},
    ArrowDef{key:"strong_strength",name:"flecha de forca ii",kind:Strength,amplifier:1,potion_ticks:1800},
    ArrowDef{key:"swiftness",name:"flecha de velocidade",kind:Speed,amplifier:0,potion_ticks:3600},
    ArrowDef{key:"long_swiftness",name:"flecha de velocidade longa",kind:Speed,amplifier:0,potion_ticks:9600},
    ArrowDef{key:"strong_swiftness",name:"flecha de velocidade ii",kind:Speed,amplifier:1,potion_ticks:1800},
    ArrowDef{key:"fire_resistance",name:"flecha de resistencia ao fogo",kind:FireResistance,amplifier:0,potion_ticks:3600},
    ArrowDef{key:"long_fire_resistance",name:"flecha de resistencia ao fogo longa",kind:FireResistance,amplifier:0,potion_ticks:9600},
    ArrowDef{key:"night_vision",name:"flecha de visao noturna",kind:NightVision,amplifier:0,potion_ticks:3600},
    ArrowDef{key:"long_night_vision",name:"flecha de visao noturna longa",kind:NightVision,amplifier:0,potion_ticks:9600},
    ArrowDef{key:"water_breathing",name:"flecha de respiracao aquatica",kind:WaterBreathing,amplifier:0,potion_ticks:3600},
    ArrowDef{key:"long_water_breathing",name:"flecha de respiracao aquatica longa",kind:WaterBreathing,amplifier:0,potion_ticks:9600},
    ArrowDef{key:"weakness",name:"flecha de fraqueza",kind:Weakness,amplifier:0,potion_ticks:1800},
    ArrowDef{key:"long_weakness",name:"flecha de fraqueza longa",kind:Weakness,amplifier:0,potion_ticks:4800},
    ArrowDef{key:"poison",name:"flecha de veneno",kind:Poison,amplifier:0,potion_ticks:900},
    ArrowDef{key:"long_poison",name:"flecha de veneno longa",kind:Poison,amplifier:0,potion_ticks:1800},
    ArrowDef{key:"strong_poison",name:"flecha de veneno ii",kind:Poison,amplifier:1,potion_ticks:432},
    ArrowDef{key:"slowness",name:"flecha de lentidao",kind:Slowness,amplifier:0,potion_ticks:1800},
    ArrowDef{key:"long_slowness",name:"flecha de lentidao longa",kind:Slowness,amplifier:0,potion_ticks:4800},
    ArrowDef{key:"strong_slowness",name:"flecha de lentidao iv",kind:Slowness,amplifier:3,potion_ticks:400},
    ArrowDef{key:"leaping",name:"flecha de salto",kind:Leaping,amplifier:0,potion_ticks:3600},
    ArrowDef{key:"long_leaping",name:"flecha de salto longa",kind:Leaping,amplifier:0,potion_ticks:9600},
    ArrowDef{key:"strong_leaping",name:"flecha de salto ii",kind:Leaping,amplifier:1,potion_ticks:1800},
];

pub fn definition(id:ItemId)->Option<&'static ArrowDef>{DEFS.get(id.0.checked_sub(FIRST)? as usize).filter(|d|!d.kind.is_instant())}
pub fn item_for_key(key:&str)->Option<ItemId>{
    let key=key.strip_prefix("minecraft:").unwrap_or(key);
    DEFS.iter().position(|d|d.key==key&&!d.kind.is_instant()).map(|i|ItemId(FIRST+i as u16))
}
pub fn item_for_name(name:&str)->Option<ItemId>{DEFS.iter().position(|d|d.name==name&&!d.kind.is_instant()).map(|i|ItemId(FIRST+i as u16))}
pub fn effect(id:ItemId)->Option<ArrowEffect>{
    let d=definition(id)?;
    Some(ArrowEffect{kind:d.kind,amplifier:d.amplifier,ticks:(d.potion_ticks/8).max(1),item:Some(id)})
}
pub fn stray_effect()->ArrowEffect{ArrowEffect{kind:Slowness,amplifier:0,ticks:600,item:None}}
/// Flecha de veneno do bogged (efeito próprio, sem item recuperável).
pub fn bogged_effect()->ArrowEffect{ArrowEffect{kind:Poison,amplifier:0,ticks:crate::mobs_novos::BOGGED_POISON_TICKS,item:None}}
pub fn valid(effect:ArrowEffect)->bool{match effect.item{Some(id)=>self::effect(id)==Some(effect),None=>effect==stray_effect()||effect==bogged_effect()}}
pub fn is_ammo(item:ItemId)->bool{item==crate::item::ITEM_ARROW||item==crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL||definition(item).is_some()}
pub fn color_index(kind:EffectKind)->Option<u16>{[Healing,Harming,Regeneration,Strength,Speed,FireResistance,NightVision,WaterBreathing,Weakness,Poison,Slowness,Leaping].iter().position(|&k|k==kind).map(|i|i as u16)}

/// V106 stores only the added arrow metadata. V78 retains the canonical
/// ordered flight vector and its original bytes. No arrow => no footer.
use crate::{dimension::Dimension,endgame::{EndgameState,Projectile,ProjectileKind},save::{SaveGame,SaveError,save_version_of},texpack::crc32};
pub(crate) const VERSION:u32=106;
fn supports(p:&Projectile,e:ArrowEffect)->bool{
    valid(e)&&match p.kind{
        ProjectileKind::PlayerArrow=>e.item.is_some()||(!p.recoverable&&p.lifetime==1.&&p.origin==crate::endgame::ProjectileOrigin::Player),
        ProjectileKind::DispenserArrow=>e.item.is_some(),
        ProjectileKind::SkeletonArrow=>e.item.is_none()&&matches!(p.origin,crate::endgame::ProjectileOrigin::Mob{kind:crate::mobs::MobKind::Stray,..})&&e==stray_effect()
            ||e.item.is_none()&&matches!(p.origin,crate::endgame::ProjectileOrigin::Mob{kind:crate::mobs::MobKind::Bogged,..})&&e==bogged_effect(),
        _=>false,
    }
}
pub(crate) fn wrap<'a>(mut base:Vec<u8>,states:impl IntoIterator<Item=(Dimension,&'a EndgameState)>,worlds:impl IntoIterator<Item=&'a crate::world::World>)->Vec<u8>{
    let mut rows=Vec::new();
    for (dim,s) in states{
        let entries=s.projectiles.iter().enumerate().filter_map(|(i,p)|{
            // Missing required custom metadata must fail the atomic
            // write, never be silently serialized as a plain Stray shot.
            let effect=p.arrow_effect.or_else(||match p.origin{
                crate::endgame::ProjectileOrigin::Mob{kind:crate::mobs::MobKind::Stray,..}=>Some(ArrowEffect{ticks:0,..stray_effect()}),
                crate::endgame::ProjectileOrigin::Mob{kind:crate::mobs::MobKind::Bogged,..}=>Some(ArrowEffect{ticks:0,..bogged_effect()}),
                _=>None,
            });
            effect.map(|e|(i,e))
        }).collect::<Vec<_>>();
        if !entries.is_empty(){rows.push((dim,entries));}
    }
    let mut strays:Vec<_>=worlds.into_iter().filter(|w|!w.stray_records().is_empty()).collect();
    if rows.is_empty()&&strays.is_empty(){return base;}
    strays.sort_by_key(|w|w.dimension.id());
    rows.sort_by_key(|(d,_)|d.id());
    let mut payload=b"ARW1".to_vec();payload.push(rows.len()as u8);
    for (dim,entries) in rows{
        payload.push(dim.id());payload.extend_from_slice(&(entries.len()as u16).to_le_bytes());
        for (index,e) in entries{
            payload.extend_from_slice(&(index as u16).to_le_bytes());
            payload.push(e.kind.id());payload.push(e.amplifier);payload.extend_from_slice(&e.ticks.to_le_bytes());
            payload.extend_from_slice(&e.item.map_or(u16::MAX,|i|i.0).to_le_bytes());
        }
    }
    payload.push(strays.len()as u8);
    for w in strays{
        payload.push(w.dimension.id());
        let bodies:Vec<_>=w.stray_records().iter().map(|r|r.body).collect();
        let mut encoded=Vec::new();crate::cave_spider::encode(&bodies,&mut encoded);
        payload.extend_from_slice(&(encoded.len()as u32).to_le_bytes());payload.extend_from_slice(&encoded);
        for r in w.stray_records(){payload.extend_from_slice(&r.shoot.to_le_bytes());}
    }
    let inner=save_version_of(&base).unwrap();
    base.truncate(base.len()-4);base.extend_from_slice(&payload);
    base.extend_from_slice(&(payload.len()as u32).to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(b"ARF1");
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());base
}
pub(crate) fn split(bytes:&[u8])->Result<(Vec<u8>,&[u8]),SaveError>{
    if bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(SaveError::CorruptChunk);}
    let (body,checksum)=bytes.split_at(bytes.len()-4);
    if crc32(body)!=u32::from_le_bytes(checksum.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let footer=body.len()-12;if &body[footer+8..]!=b"ARF1"{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
    if n<5||n>3*1024*10+3*256*300+64{return Err(SaveError::CorruptChunk);}
    let at=footer.checked_sub(n).filter(|&x|x>=8).ok_or(SaveError::CorruptChunk)?;
    let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());if inner==VERSION{return Err(SaveError::CorruptChunk);}
    let mut base=body[..at].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());
    Ok((base,&body[at..footer]))
}
struct Reader<'a>{bytes:&'a[u8],at:usize}
impl<'a> Reader<'a>{
    fn take(&mut self,n:usize)->Result<&'a[u8],SaveError>{let end=self.at.checked_add(n).ok_or(SaveError::CorruptChunk)?;let b=self.bytes.get(self.at..end).ok_or(SaveError::Truncated)?;self.at=end;Ok(b)}
    fn u8(&mut self)->Result<u8,SaveError>{Ok(self.take(1)?[0])}
    fn u16(&mut self)->Result<u16,SaveError>{Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))}
    fn u32(&mut self)->Result<u32,SaveError>{Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))}
}
pub(crate) fn valid_loaded_flight(game:&SaveGame)->bool{
    let valid_state=|s:&EndgameState|s.projectiles.iter().all(|p|{
        if matches!(p.origin,crate::endgame::ProjectileOrigin::Mob{kind:crate::mobs::MobKind::Stray,..})
            &&p.arrow_effect!=Some(stray_effect()){return false;}
        if matches!(p.origin,crate::endgame::ProjectileOrigin::Mob{kind:crate::mobs::MobKind::Bogged,..})
            &&p.arrow_effect!=Some(bogged_effect()){return false;}
        if let Some(pickup)=p.arrow_pickup{
            if definition(pickup.item).is_some()&&p.arrow_effect!=effect(pickup.item){return false;}
            if let Some(e)=p.arrow_effect{if e.item!=Some(pickup.item){return false;}}
        }
        true
    });
    valid_state(&game.endgame)&&game.others.iter().all(|s|valid_state(&s.endgame))
}
pub(crate) fn restore_save(game:&mut SaveGame,payload:&[u8])->Result<(),SaveError>{
    let mut r=Reader{bytes:payload,at:0};if r.take(4)?!=b"ARW1"{return Err(SaveError::CorruptChunk);}
    let n=r.u8()?;if n>3{return Err(SaveError::CorruptChunk);}
    let mut seen=std::collections::HashSet::new();
    for _ in 0..n{
        let dim=Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
        if !seen.insert(dim.id()){return Err(SaveError::CorruptChunk);}
        let state=if dim==game.dimension{&mut game.endgame}else{&mut game.others.iter_mut().find(|d|d.dimension==dim).ok_or(SaveError::CorruptChunk)?.endgame};
        let count=r.u16()?as usize;if count==0||count>state.projectiles.len()||count>1024{return Err(SaveError::CorruptChunk);}
        let mut previous=None;
        for _ in 0..count{
            let index=r.u16()?as usize;if previous.is_some_and(|p|p>=index){return Err(SaveError::CorruptChunk);}previous=Some(index);
            let kind=EffectKind::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
            let amplifier=r.u8()?;let ticks=r.u32()?;let item=r.u16()?;
            let effect=ArrowEffect{kind,amplifier,ticks,item:(item!=u16::MAX).then_some(ItemId(item))};
            let p=state.projectiles.get_mut(index).ok_or(SaveError::CorruptChunk)?;
            if !supports(p,effect)||p.arrow_effect.is_some()||p.arrow_pickup.is_some_and(|pickup|effect.item!=Some(pickup.item)){return Err(SaveError::CorruptChunk);}
            p.arrow_effect=Some(effect);
        }
    }
    let count=r.u8()?;if count>3||count==0&&n==0{return Err(SaveError::CorruptChunk);}
    let mut seen_stray=std::collections::HashSet::new();
    for _ in 0..count{
        let dim=Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
        if !seen_stray.insert(dim.id()){return Err(SaveError::CorruptChunk);}
        let bytes=r.u32()?as usize;if bytes>256*300+2{return Err(SaveError::CorruptChunk);}
        let inner=r.take(bytes)?;let mut decoder=crate::cave_spider::Reader{bytes:inner,at:0};
        let bodies=decoder.records_for(20.)?;if decoder.at!=bytes{return Err(SaveError::CorruptChunk);}
        let mut rows=Vec::with_capacity(bodies.len());for body in bodies{
            let shoot=f32::from_le_bytes(r.take(4)?.try_into().unwrap());
            rows.push(StrayRecord{body,shoot});
        }
        let (w,villagers)=if game.dimension==dim{(&mut game.world,&game.village_mobs)}else{
            let x=game.others.iter_mut().find(|x|x.dimension==dim).ok_or(SaveError::CorruptChunk)?;(&mut x.world,&x.village_mobs)};
        let farm=w.farm_records();
        if rows.iter().any(|r|villagers.iter().any(|m|m.id==r.body.id)||farm.iter().any(|m|m.id==r.body.id)
            ||w.squid_records().iter().any(|m|m.id==r.body.id)||w.wolf_records().iter().any(|m|m.id==r.body.id)
            ||w.armadillo_records().iter().any(|m|m.id==r.body.id)||w.witch_records().iter().any(|m|m.id==r.body.id)||w.slime_records().iter().any(|m|m.id==r.body.id)
            ||w.husk_records().iter().any(|m|m.id==r.body.id)||w.cave_spider_records().iter().any(|m|m.id==r.body.id)){return Err(SaveError::CorruptChunk);}
        if !w.set_stray_records(&rows){return Err(SaveError::CorruptChunk);}
    }
        let valid_stray_flight=|s:&EndgameState|s.projectiles.iter().all(|p|{
        (!matches!(p.origin,crate::endgame::ProjectileOrigin::Mob{kind:crate::mobs::MobKind::Stray,..})||p.arrow_effect==Some(stray_effect()))
        &&(!matches!(p.origin,crate::endgame::ProjectileOrigin::Mob{kind:crate::mobs::MobKind::Bogged,..})||p.arrow_effect==Some(bogged_effect()))
    });
    if r.at!=payload.len()||!valid_stray_flight(&game.endgame)||game.others.iter().any(|d|!valid_stray_flight(&d.endgame)){return Err(SaveError::CorruptChunk);}
    game.versao=VERSION;Ok(())
}
/// Exact MobEffects color values from Java 1.21.1 registration.
pub fn color(kind:EffectKind)->Option<[u8;3]>{
    const RGB:[[u8;3];12]=[
        [248,36,35],[169,101,106],[205,92,171],[255,199,0],[51,235,255],
        [255,153,0],[194,255,102],[152,218,192],[72,77,72],[135,163,99],
        [139,175,224],[253,255,132],
    ];
    color_index(kind).map(|i|RGB[i as usize])
}

/// Vanilla effect translation key, used by the existing Java tooltip renderer.
pub fn effect_translation_key(kind:EffectKind)->&'static str{match kind{
 Healing=>"effect.minecraft.instant_health",Harming=>"effect.minecraft.instant_damage",Regeneration=>"effect.minecraft.regeneration",
 Strength=>"effect.minecraft.strength",Speed=>"effect.minecraft.speed",FireResistance=>"effect.minecraft.fire_resistance",
 NightVision=>"effect.minecraft.night_vision",WaterBreathing=>"effect.minecraft.water_breathing",Weakness=>"effect.minecraft.weakness",
 Poison=>"effect.minecraft.poison",Slowness=>"effect.minecraft.slowness",Leaping=>"effect.minecraft.jump_boost",_=>"",}}

#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct StrayRecord{pub body:crate::cave_spider::Record,pub shoot:f32}
pub(crate) fn snapshot_strays(mobs:&[crate::mobs::Mob])->Vec<StrayRecord>{mobs.iter().filter_map(|m|m.stray_record()).collect()}
pub(crate) fn valid_strays(rows:&[StrayRecord])->bool{
 let body:Vec<_>=rows.iter().map(|r|r.body).collect();crate::cave_spider::valid_for(&body,20.)&&rows.iter().all(|r|r.shoot.is_finite()&&(0. ..=120.).contains(&r.shoot))
}
pub(crate) fn restore_strays(mobs:&mut Vec<crate::mobs::Mob>,rows:&[StrayRecord])->bool{
 if !valid_strays(rows)||rows.iter().any(|r|mobs.iter().any(|m|m.id==r.body.id)){return false;}
 mobs.extend(rows.iter().copied().map(crate::mobs::Mob::from_stray_record));true
}

#[cfg(test)]
#[test]
fn tipped_arrow_registry_ticks_and_stack_identity(){
    let reg=crate::item::ItemRegistry::new();let ids:Vec<_>=reg.ids().collect();
    let catalog=crate::hud::creative_catalog(&reg);
    let combat=crate::hud::creative_tab_offers(&reg,crate::hud::CreativeTab::Combat,"",&crate::vanilla_data::display_name_or);
    let mut n=0;
    for (i,d) in DEFS.iter().enumerate(){
        let id=ItemId(FIRST+i as u16);
        if d.kind.is_instant(){assert!(reg.get(id).is_none());continue;}
        assert_eq!(ids.iter().filter(|&&x|x==id).count(),1);assert!(catalog.contains(&id));assert!(combat.contains(&crate::hud::CreativeOffer::Item(id)));assert_eq!(reg.max_stack(id),64);
        assert_eq!(item_for_key(d.key),Some(id));assert_eq!(effect(id).unwrap().ticks,(d.potion_ticks/8).max(1));n+=1;
    }
    assert_eq!(n,26);
    let slow=item_for_key("minecraft:slowness").unwrap();let long=item_for_key("long_slowness").unwrap();
    let weak=crate::item::ItemStack::new(&reg,slow,10);let other=crate::item::ItemStack::new(&reg,long,10);
    assert!(!weak.can_merge(&other,&reg));assert!(weak.can_merge(&weak,&reg));
    assert_eq!(effect(slow).unwrap().ticks,225);assert_eq!(effect(long).unwrap().ticks,600);
    assert_eq!(effect(item_for_key("strong_poison").unwrap()).unwrap().ticks,54);
    assert_eq!(stray_effect().ticks,600);assert_eq!(stray_effect().item,None);
    assert_eq!(color(Slowness),Some([139,175,224]));
    assert!(item_for_key("invisibility").is_none());assert!(item_for_key("healing").is_none());
    println!("TIPPED_REGISTRY_OK supported=26 reserved_instant=4 sparse=1 stacks=1 slow=225 stray=600 poison2=54");
}

#[cfg(test)]
#[test]
fn stray_loot_constant_potion_and_limit(){
    use crate::{item::ItemRegistry,mobs::MobKind,vanilla_data::load_from_path};
    let tmp=std::env::temp_dir().join(format!("tc-stray-loot-{}",std::process::id()));
    let root=tmp.join("data/minecraft/loot_table/entities");std::fs::create_dir_all(&root).unwrap();
    struct Remove(std::path::PathBuf);impl Drop for Remove{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Remove(tmp.clone());
    // Synthetic fixture exercises the exact set_potion, player gate and
    // enchanted_count limit; no Mojang loot table distributed.
    let fixture=r#"{"type":"minecraft:entity","pools":[{"rolls":1,"conditions":[{"condition":"minecraft:killed_by_player"}],"entries":[{"type":"minecraft:item","name":"minecraft:tipped_arrow","functions":[{"function":"minecraft:set_count","count":{"type":"minecraft:uniform","min":0,"max":1}},{"function":"minecraft:enchanted_count_increase","enchantment":"minecraft:looting","count":{"type":"minecraft:uniform","min":0,"max":1},"limit":1},{"function":"minecraft:set_potion","id":"minecraft:slowness"}]}]}]}"#;
    std::fs::write(root.join("stray.json"),fixture).unwrap();
    let data=load_from_path(&tmp).unwrap();let registry=ItemRegistry::new();let table=data.mob_loot(MobKind::Stray).unwrap();
    let item=item_for_key("slowness").unwrap();let mut total=0;
    for seed in 1..=512{
        let mut ctx=crate::vanilla_loot::LootContext::new(seed);
        assert!(data.roll_loot(table,&ctx,&registry).is_empty());
        ctx.killed_by_player=true;
        let rolls=data.roll_loot(table,&ctx,&registry);
        assert!(rolls.iter().all(|d|d.item==item&&d.count==1));total+=rolls.len();
        ctx.looting=3;assert!(data.roll_loot(table,&ctx,&registry).iter().all(|d|d.item==item&&d.count==1));
    }
    assert!(total>0);
    println!("STRAY_LOOT_OK seeds=512 player_gate=1 set_potion=1 limit_one=1");
}

#[cfg(test)]
#[test]
fn tipped_v106_exact_inner_dimensions_and_corruption(){
    use crate::{save,save::SaveExtras,world::World,math::Vec3,endgame::ProjectileOrigin,mobs::{Mob,MobKind}};
    use std::collections::HashMap;
    fn encode(w:&World,end:&EndgameState)->Vec<u8>{
        let f=HashMap::new();let c=HashMap::new();let b=HashMap::new();let e=HashMap::new();let a=HashMap::new();
        save::game_to_bytes_extras(w,None,&SaveExtras{furnaces:&f,chests:&c,button_timers:&b,enchanting:&e,anvils:&a,tech:None,village:None,endgame:Some(end),structures:None,brewing:None,wither:None,beacons:None})
    }
    let mut w=World::new(906);let mut end=EndgameState::default();let slow=item_for_key("slowness").unwrap();
    let mut p=Projectile::new(ProjectileKind::PlayerArrow,Vec3::new(5.5,150.,5.5),Vec3::new(10.,0.,0.),3.).with_origin(ProjectileOrigin::Player);
    p.recoverable=true;end.projectiles.push(p);
    let h=Mob::new(MobKind::CaveSpider,Vec3::new(7.5,150.,7.5),10401);
    assert!(w.set_qa_cave_spiders(&[h]));
    let base=encode(&w,&end);assert_eq!(save_version_of(&base),Some(104));
    p.arrow_effect=effect(slow);end.projectiles[0]=p;
    let mut stray=Mob::new(MobKind::Stray,Vec3::new(8.5,150.,8.5),10601);stray.shoot_cooldown=0.7;
    assert!(w.set_qa_strays(&[stray]));
    let bytes=encode(&w,&end);assert_eq!(save_version_of(&bytes),Some(106));
    let (inner,payload)=split(&bytes).unwrap();assert_eq!(inner,base);
    let got=save::game_from_bytes(&bytes).unwrap();assert_eq!(got.endgame.projectiles,end.projectiles);assert_eq!(got.world.stray_records(),w.stray_records());
    assert_eq!(encode(&got.world,&got.endgame),bytes);
    let mut bad=bytes.clone();let start=bytes.len()-4-12-payload.len();
    // first effect index is after magic,count,dim,count; corrupt ticks
    bad[start+12]^=1;let n=bad.len()-4;let crc=crc32(&bad[..n]);bad[n..].copy_from_slice(&crc.to_le_bytes());
    assert!(save::game_from_bytes(&bad).is_err());
    assert!(w.set_qa_strays(&[]));end.projectiles[0].arrow_effect=None;assert_eq!(encode(&w,&end),base);
    end.projectiles[0]=Projectile::skeleton_arrow(Vec3::new(5.,150.,5.),Vec3::new(8.,150.,5.)).with_origin(ProjectileOrigin::Mob{kind:MobKind::Stray,id:10601});
    let missing=encode(&w,&end);assert_eq!(save_version_of(&missing),Some(106));assert!(save::game_from_bytes(&missing).is_err());
    println!("TIPPED_V106_OK prior104=1 exact=1 reopens=1 corrupt_refused=1 removal=1 missing_stray_refused=1");
}
