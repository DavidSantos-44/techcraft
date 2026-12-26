//! Runtime-local, source-specific farm loot catalog for fictional game
//! Creeper encounters. No original loot table is embedded: only the
//! 1.21.1 raw digest manifest and code-owned conversion are shipped.
//! Roll through the existing engine loot RNG (distribution adapter,
//! not an assertion of the Java global random-sequence stream).
use std::collections::HashMap;
use crate::{mobs::{Mob,MobKind},vanilla_data::{Json,IdResolver,parse_json},vanilla_loot::{LootTable,LootContext,convert_creeper_farm_table,LootActor},
    item::{ItemRegistry,ItemStack,persistable_stack},creeper_game_damage::FarmExplosionStage};

pub(crate) const FARM_TABLE_HASHES:[(&str,&str);21]=[
    ("entities/chicken","543b217521a757bb96e19eb1a6ee6b03b71b3afcdad249bde853d901fdb55ef9"),
    ("entities/cow","b4fed92e5c0068f160f28e54bfcf52120dc97646d202244420ebf24600cf5a28"),
    ("entities/pig","e38231836b8cd3e27358afa87e46e47462da4f9386403edddb37ffe620076bb3"),
    ("entities/rabbit","2b7b0c2d0e3cca2c4c30d965f2eeb31d13373c39863b4ce95e79ca0e5ad4ae2a"),
    ("entities/sheep","a3d563f6d2d52a31e2ca286745210de99cddea86071b2b8c5811ef2c11a035ac"),
    ("entities/sheep/black","0c7f3268b79fe393708b993d9045ade8f80a1d22f66b489f315ac9dcfafb3b6a"),
    ("entities/sheep/blue","c01f69412eb802b3c5e280c296c2cbdd56a5caed961004819a3a72b21ced4603"),
    ("entities/sheep/brown","1101250155f3d57f080525c88922d4439a64125645f21672a43e2e950fc96091"),
    ("entities/sheep/cyan","e73e888061cf58440dd5ead5636506074bd97e755ddf3e87e318ae188cc5744e"),
    ("entities/sheep/gray","c3d1725ab34167530ef99c5dc6228567fbe6e3735caaea9989166879b3e614cd"),
    ("entities/sheep/green","1ce5526b7d0da3a372a6d902c351a9df826074455c1c21153b31105db4331ae7"),
    ("entities/sheep/light_blue","feafa0b2f42cc51110c326887fc46569b86f065557769623105c5f11fc09a7e4"),
    ("entities/sheep/light_gray","a72041023ebdd1cebe72201fe2140145573340d03abbac662aacf2667219f6d2"),
    ("entities/sheep/lime","a3d8a4a0fd274d49d34fe4c403885f3e7f538ab8e42fb2f5df3587b234d16e4f"),
    ("entities/sheep/magenta","5987730c3f85d9d85a6a86fa33fdc3d1e6d02f1fa6c5c35bdc90c4cbe0271525"),
    ("entities/sheep/orange","4faebbb94474de25bcdc132c3ec8de0bbbcd7953f62a1c5f03a0e52116a79f70"),
    ("entities/sheep/pink","534fc2cf581cd0b0ac347515e0b5dfc2f14a0757f150fddcc20b9abce004f3d2"),
    ("entities/sheep/purple","eaea77efdec5fb26bb10e6080704e07e26012347a31a4f6701cee6a4d27f40a6"),
    ("entities/sheep/red","e03414d67b07bdeaa09a863bfdcf78762a1c4074ba19140aa8990565752b37f6"),
    ("entities/sheep/white","9f5bbe28450a8abe86cc1e176d21f80cd877d0fe71192299499ee7ac387be5e0"),
    ("entities/sheep/yellow","1a4c9525c9f2a7f7e2cba0301f52e584a47c97c40f241febf5da1d0528bdf33d"),
];
const PREFIX:&str="data/minecraft/loot_table/";
pub(crate) fn selected_key(path:&str)->Option<&'static str>{
    let key=path.strip_prefix(PREFIX)?.strip_suffix(".json")?;
    FARM_TABLE_HASHES.iter().find(|(k,_)|*k==key).map(|(k,_)|*k)
}
pub(crate) struct Catalog{tables:HashMap<String,LootTable>}
impl Catalog{
    pub(crate) fn from_local_jar(path:&std::path::Path)->Result<Self,String>{
        Self::from_rows(crate::vanilla_data::read_local_creeper_farm_loot(path)?,&FARM_TABLE_HASHES)
    }
    fn from_rows(rows:Vec<(String,Vec<u8>)>,expected:&[(&str,&str)])->Result<Self,String>{
        if rows.len()!=expected.len(){return Err("farm loot catalog incomplete".into());}
        let mut raw:HashMap<String,Json>=HashMap::new();
        for(key,bytes)in rows{
            let digest=expected.iter().find(|(k,_)|*k==key).ok_or("unexpected farm loot table")?.1;
            if bytes.len()>16*1024||crate::updater::sha256_hex(&bytes)!=digest{
                return Err(format!("farm loot source mismatch: {key}"));
            }
            if raw.insert(key.clone(),parse_json(&bytes)?).is_some(){return Err("duplicate farm loot table".into());}
        }
        let resolver=IdResolver::new();
        let mut tables=HashMap::new();
        for(key,table)in &raw{
            let baked=convert_creeper_farm_table(table,&resolver,&raw).map_err(|e|format!("{key}: {e}"))?;
            if baked.is_empty(){return Err(format!("empty farm loot table: {key}"));}
            tables.insert(key.clone(),baked);
        }
        Ok(Self{tables})
    }
    fn table_for(&self,body:&Mob)->Option<&LootTable>{
        let key=match body.kind{
            MobKind::Cow=>"entities/cow".to_owned(),
            MobKind::Pig=>"entities/pig".to_owned(),
            MobKind::Chicken=>"entities/chicken".to_owned(),
            MobKind::Rabbit=>"entities/rabbit".to_owned(),
            MobKind::Sheep if body.is_sheared()=>"entities/sheep".to_owned(),
            MobKind::Sheep=>format!("entities/sheep/{}",body.wool_color().art().block_id.strip_suffix("_wool")?),
            _=>return None,
        };
        self.tables.get(&key)
    }
    /// Explicit observed on-fire state is required. The generic burn
    /// timer is not a persistent fire flag for these passive bodies.
    pub(crate) fn roll_death(&self,stage:&FarmExplosionStage,on_fire:Option<bool>,
        items:&ItemRegistry,seed:u64)->Option<Vec<ItemStack>>{
        let death=stage.death?;
        let body=&stage.hit.body;
        let actor=LootActor::Mob(MobKind::Creeper);
        if !death.loot_eligible||!stage.hit.receipt.died||body.health!=0.||body.is_juvenile()
            ||body.eco_id.is_some()||body.pig_saddled()||body.id!=stage.receiver.body_id
            ||death.cause.attacker!=Some(actor)||death.cause.direct!=Some(actor)||death.advancement_player_cause{return None;}
        let mut ctx=LootContext::new(seed);
        ctx.damage=death.cause;ctx.has_entity=true;ctx.on_fire=on_fire?;
        ctx.killed_by_player=death.recent_player_loot;
        // Looting remains zero (the actual source is not the credited
        // player). No block-explosion decay applies to entity drops.
        let stacks=self.table_for(body)?.roll(&ctx,items,&crate::furnace::own_smelt_recipe);
        stacks.iter().all(|s|persistable_stack(*s,items)).then_some(stacks)
    }
}

#[test]
fn creeper_game_damage_farm_loot_verified_catalog_and_source_context(){
    use crate::{dye_palette::DyeColor,item::{ITEM_RAW_BEEF,ITEM_COOKED_BEEF,ITEM_RAW_MUTTON,ITEM_COOKED_MUTTON},
        math::{Vec3,IVec3},world::World,chunk::ChunkPos,block::AIR,creeper_game_effect::Power,
        creeper_game_damage::{FarmReceiver,FarmExplosionAdmission,stage_farm_explosion},
        vanilla_loot::convert_table};
    // Original synthetic fixtures. The direct-attacker predicate has
    // the audited source shape; yields and unrelated fields are test data.
    let smelt=r##"{"function":"minecraft:furnace_smelt","conditions":[{"condition":"minecraft:any_of","terms":[{"condition":"minecraft:entity_properties","entity":"this","predicate":{"flags":{"is_on_fire":true}}},{"condition":"minecraft:entity_properties","entity":"direct_attacker","predicate":{"equipment":{"mainhand":{"predicates":{"minecraft:enchantments":[{"enchantments":"#minecraft:smelts_loot"}]}}}}}]}]}"##;
    let base=|name:&str|format!(r#"{{"type":"minecraft:entity","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}","functions":[{smelt}]}}]}}]}}"#);
    let mut rows=vec![
        ("entities/cow".to_owned(),base("beef").into_bytes()),
        ("entities/pig".to_owned(),base("porkchop").into_bytes()),
        ("entities/chicken".to_owned(),base("chicken").into_bytes()),
        ("entities/rabbit".to_owned(),base("rabbit").into_bytes()),
        ("entities/sheep".to_owned(),base("mutton").into_bytes()),
    ];
    for color in DyeColor::ALL{
        let wool=color.art().block_id;let key=format!("entities/sheep/{}",wool.strip_suffix("_wool").unwrap());
        rows.push((key,format!(r#"{{"type":"minecraft:entity","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{wool}"}}]}},{{"rolls":1,"entries":[{{"type":"minecraft:loot_table","value":"minecraft:entities/sheep"}}]}}]}}"#).into_bytes()));
    }
    let own:Vec<_>=rows.iter().map(|(k,b)|(k.clone(),crate::updater::sha256_hex(b))).collect();
    let expected:Vec<_>=own.iter().map(|(k,v)|(k.as_str(),v.as_str())).collect();
    assert_eq!(rows.len(),21);
    assert!(Catalog::from_rows(rows.clone(),&FARM_TABLE_HASHES).is_err(),"synthetic assets cannot impersonate the local source");
    let mut tampered=rows.clone();tampered[0].1.push(b' ');
    assert!(Catalog::from_rows(tampered,&expected).is_err());
    let mut missing=rows.clone();missing.pop();assert!(Catalog::from_rows(missing,&expected).is_err());
    let mut duplicate=rows.clone();duplicate[0]=duplicate[1].clone();assert!(Catalog::from_rows(duplicate,&expected).is_err());
    let raw=HashMap::new();
    let data=parse_json(&rows[0].1).unwrap();
    assert!(convert_table(&data,&IdResolver::new(),&raw).is_ok(),"legacy converter retains its existing equipment predicate policy");
    let bad=String::from_utf8(rows[0].1.clone()).unwrap().replace("#minecraft:smelts_loot","#minecraft:other_unknown");
    let bad=parse_json(bad.as_bytes()).unwrap();
    assert!(convert_table(&bad,&IdResolver::new(),&raw).is_ok(),"legacy broad policy remains unchanged");
    assert!(convert_creeper_farm_table(&bad,&IdResolver::new(),&raw).is_err(),"source-specific converter refuses other equipment predicates");
    let catalog=Catalog::from_rows(rows,&expected).unwrap();
    let mut w=World::new(73);w.ensure_chunk(ChunkPos::new(0,0));
    for x in 3..13{for z in 3..13{for y in 248..254{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let center=Vec3::new(5.5,250.,8.5);let feet=Vec3::new(8.5,250.,8.5);
    let stage=|body:&Mob|match stage_farm_explosion(&w,Power::Ordinary,center,body,FarmReceiver::fresh_observed(body)){
        FarmExplosionAdmission::Known(s)=>s,_=>panic!("actual farm body refused"),
    };
    let items=ItemRegistry::new();let cow=Mob::new(MobKind::Cow,feet,101);let s=stage(&cow);
    assert!(catalog.roll_death(&s,None,&items,7).is_none());
    assert_eq!(catalog.roll_death(&s,Some(false),&items,7).unwrap(),vec![ItemStack::new(&items,ITEM_RAW_BEEF,1)]);
    assert_eq!(catalog.roll_death(&s,Some(true),&items,7).unwrap(),vec![ItemStack::new(&items,ITEM_COOKED_BEEF,1)]);
    for color in DyeColor::ALL{
        let mut sheep=Mob::new(MobKind::Sheep,feet,103);sheep.restore_wool_color(color);
        let dry=catalog.roll_death(&stage(&sheep),Some(false),&items,7).unwrap();
        assert!(dry.contains(&ItemStack::new(&items,color.wool(),1)));
        assert!(dry.contains(&ItemStack::new(&items,ITEM_RAW_MUTTON,1)));assert_eq!(dry.len(),2);
        let hot=catalog.roll_death(&stage(&sheep),Some(true),&items,7).unwrap();
        assert!(hot.contains(&ItemStack::new(&items,color.wool(),1)));
        assert!(hot.contains(&ItemStack::new(&items,ITEM_COOKED_MUTTON,1)));assert_eq!(hot.len(),2);
        sheep.restore_sheared(true);
        assert_eq!(catalog.roll_death(&stage(&sheep),Some(false),&items,7).unwrap(),vec![ItemStack::new(&items,ITEM_RAW_MUTTON,1)]);
    }
    println!("CREEPER_GAME_FARM_LOOT_OK pinned_manifest21=1 synthetic_only=1 wrong_hash_refused=1 duplicate_refused=1 missing_refused=1 generic_converter_unchanged=1 exact_direct_predicate=1 actual_fire_required=1 color16_nested=1 sheared_base=1");
}

#[test]
fn creeper_game_damage_farm_loot_local_jar_scope(){
    fn le16(b:&mut Vec<u8>,n:u16){b.extend(n.to_le_bytes());}
    fn le32(b:&mut Vec<u8>,n:u32){b.extend(n.to_le_bytes());}
    fn stored_zip(rows:&[(String,Vec<u8>)])->Vec<u8>{
        let mut out=Vec::new();let mut central=Vec::new();
        for(name,data)in rows{
            let at=out.len()as u32;let crc=crate::texpack::crc32(data);let sz=data.len()as u32;
            le32(&mut out,0x04034b50);le16(&mut out,20);for _ in 0..4{le16(&mut out,0);}
            le32(&mut out,crc);le32(&mut out,sz);le32(&mut out,sz);le16(&mut out,name.len()as u16);le16(&mut out,0);
            out.extend(name.as_bytes());out.extend(data);
            le32(&mut central,0x02014b50);le16(&mut central,20);le16(&mut central,20);for _ in 0..4{le16(&mut central,0);}
            le32(&mut central,crc);le32(&mut central,sz);le32(&mut central,sz);le16(&mut central,name.len()as u16);
            for _ in 0..4{le16(&mut central,0);}le32(&mut central,0);le32(&mut central,at);central.extend(name.as_bytes());
        }
        let off=out.len()as u32;let sz=central.len()as u32;out.extend(central);
        le32(&mut out,0x06054b50);le16(&mut out,0);le16(&mut out,0);
        le16(&mut out,rows.len()as u16);le16(&mut out,rows.len()as u16);le32(&mut out,sz);le32(&mut out,off);le16(&mut out,0);out
    }
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-farm-local-{}-{nonce}",std::process::id()));
    std::fs::create_dir(&root).unwrap();
    struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _guard=Cleanup(root.clone());let path=root.join("reference.jar");
    let mut rows=vec![("version.json".to_owned(),br#"{"id":"1.21.1"}"#.to_vec())];
    for (key,_) in FARM_TABLE_HASHES{rows.push((format!("{PREFIX}{key}.json"),b"{}".to_vec()));}
    // Other entries must not be extracted by this loader.
    rows.push(("unrelated.bin".into(),vec![0xAB;32*1024]));
    std::fs::write(&path,stored_zip(&rows)).unwrap();
    assert_eq!(crate::vanilla_data::read_local_creeper_farm_loot(&path).unwrap().len(),21);
    assert!(Catalog::from_local_jar(&path).is_err(),"matching archive name/version isn't matching source bytes");
    let mut wrong=rows.clone();wrong[0].1=br#"{"id":"1.21.8"}"#.to_vec();
    std::fs::write(&path,stored_zip(&wrong)).unwrap();assert!(crate::vanilla_data::read_local_creeper_farm_loot(&path).is_err());
    let mut duplicate=rows.clone();duplicate.push(duplicate[1].clone());
    std::fs::write(&path,stored_zip(&duplicate)).unwrap();assert!(crate::vanilla_data::read_local_creeper_farm_loot(&path).is_err());
    let mut missing=rows.clone();missing.remove(2);
    std::fs::write(&path,stored_zip(&missing)).unwrap();assert!(crate::vanilla_data::read_local_creeper_farm_loot(&path).is_err());
    let mut crc=stored_zip(&rows);
    let data=30+rows[0].0.len();crc[data]^=1;
    std::fs::write(&path,&crc).unwrap();assert!(crate::vanilla_data::read_local_creeper_farm_loot(&path).is_err());
    println!("CREEPER_GAME_FARM_JAR_OK selected21=1 source_digest_refusal=1 version=1 duplicate=1 missing=1 crc=1 no_other_extraction=1");
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct DeathDraws{
    pub seed:u64,
    pub observed_on_fire:bool,
    /// XP reward provided by the caller's admitted source draw.
    /// Native adult farm reward domain is 1..=3.
    pub xp_amount:Option<u32>,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct FarmCommitReceipt{
    pub struck:Vec<u64>,
    pub deaths:Vec<u64>,
    pub drops:usize,
    pub xp_points:u32,
}
/// Signed receiver-set transaction: no ordinary-world activation.
/// All known geometry, damage outcomes, death draws, loot tables and
/// archive limits are checked before any body, receiver, drop or orb
/// is published. Randomness is supplied immutably, so a refusal cannot
/// consume the caller's stream. No terrain mutation is performed here.
pub(crate) fn commit_farm_receivers(
    world:&crate::world::World,power:crate::creeper_game_effect::Power,center:crate::math::Vec3,
    bodies:&mut Vec<Mob>,receivers:&mut std::collections::BTreeMap<u64,crate::creeper_game_damage::FarmReceiver>,
    catalog:Option<&Catalog>,do_mob_loot:bool,draws:&std::collections::BTreeMap<u64,DeathDraws>,items:&ItemRegistry,
    ground:&mut Vec<crate::drops::DroppedItem>,orbs:&mut Vec<crate::drops::XpOrb>,
)->Option<FarmCommitReceipt>{
    use crate::{creeper_game_damage::{stage_farm_explosion,FarmExplosionAdmission},
        drops::{DroppedItem,XpOrb,DROP_ARCHIVE_LIMIT,XP_ORB_ARCHIVE_LIMIT,validate_archive,validate_orb_archive},math::Vec3};
    if receivers.len()>64||draws.len()>receivers.len(){return None;}
    validate_archive(ground,items).ok()?;validate_orb_archive(orbs).ok()?;
    let mut stages=Vec::new();let mut staged_drops=Vec::new();let mut staged_orbs=Vec::new();
    let mut receipt=FarmCommitReceipt{struck:Vec::new(),deaths:Vec::new(),drops:0,xp_points:0};
    let mut used_draws=0usize;
    for(&id,&receiver)in receivers.iter(){
        let mut matches=bodies.iter().enumerate().filter(|(_,body)|body.id==id);
        let(index,body)=matches.next()?;
        if matches.next().is_some(){return None;}
        let stage=match stage_farm_explosion(world,power,center,body,receiver){
            FarmExplosionAdmission::Outside=>continue,
            FarmExplosionAdmission::Unknown=>return None,
            FarmExplosionAdmission::Known(s)=>s,
        };
        receipt.struck.push(id);
        if let Some(death)=stage.death{
            receipt.deaths.push(id);
            if do_mob_loot&&death.loot_eligible{
                let input=draws.get(&id)?;used_draws+=1;
                for stack in catalog?.roll_death(&stage,Some(input.observed_on_fire),items,input.seed)?{
                    staged_drops.push(DroppedItem::new(stack,body.pos+Vec3::new(0.,0.5,0.),Vec3::new(0.,2.,0.)));
                }
                let pos=body.pos+Vec3::new(0.,0.5,0.);
                match (death.player_xp_credit_eligible,input.xp_amount){
                    (true,Some(n @ 1..=3))=>{
                        receipt.xp_points=receipt.xp_points.checked_add(n)?;
                        // Native low XP denominations: 3, then 1.
                        if n==3{staged_orbs.push(XpOrb::new(3,pos));}
                        else{for _ in 0..n{staged_orbs.push(XpOrb::new(1,pos));}}
                    }
                    (false,None)=>{}
                    _=>return None,
                }
            }
        }
        stages.push((index,stage));
    }
    if used_draws!=draws.len()||ground.len().checked_add(staged_drops.len())?>DROP_ARCHIVE_LIMIT
        ||orbs.len().checked_add(staged_orbs.len())?>XP_ORB_ARCHIVE_LIMIT{return None;}
    validate_archive(&staged_drops,items).ok()?;validate_orb_archive(&staged_orbs).ok()?;
    // Indices came from the same immutable vector; descending removal
    // cannot invalidate a still-pending lower index.
    stages.sort_unstable_by_key(|(index,_)|std::cmp::Reverse(*index));
    for(index,stage)in stages{
        if stage.death.is_some(){bodies.remove(index);receivers.remove(&stage.receiver.body_id);}
        else{bodies[index]=stage.hit.body;receivers.insert(stage.receiver.body_id,stage.receiver);}
    }
    receipt.drops=staged_drops.len();ground.extend(staged_drops);orbs.extend(staged_orbs);Some(receipt)
}
#[test]
fn creeper_game_damage_farm_transaction_real_death_once_and_atomic_refusal(){
    use std::collections::BTreeMap;
    use crate::{math::{Vec3,IVec3},world::World,chunk::ChunkPos,block::AIR,creeper_game_effect::Power,
        creeper_game_damage::{FarmReceiver,AdmittedSource,RecentPlayer},
        item::{ITEM_RAW_BEEF,ITEM_RAW_MUTTON},drops::{DroppedItem,DROP_ARCHIVE_LIMIT}};
    // Authored fixture, deliberately not the official source yields.
    let rows=vec![
        ("entities/cow".to_owned(),br#"{"type":"minecraft:entity","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:beef"}]}]}"#.to_vec()),
        ("entities/sheep".to_owned(),br#"{"type":"minecraft:entity","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:mutton"}]}]}"#.to_vec()),
    ];
    let own:Vec<_>=rows.iter().map(|(k,b)|(k.clone(),crate::updater::sha256_hex(b))).collect();
    let expected:Vec<_>=own.iter().map(|(k,v)|(k.as_str(),v.as_str())).collect();
    let catalog=Catalog::from_rows(rows,&expected).unwrap();let items=ItemRegistry::new();
    let mut w=World::new(73);w.ensure_chunk(ChunkPos::new(0,0));
    for x in 2..15{for z in 2..15{for y in 248..254{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let center=Vec3::new(5.5,250.,8.5);
    let cow=Mob::new(MobKind::Cow,Vec3::new(8.5,250.,8.5),101);
    let mut sheep=Mob::new(MobKind::Sheep,Vec3::new(5.5,250.,11.5),103);sheep.restore_sheared(true);
    let pig=Mob::new(MobKind::Pig,Vec3::new(11.3,250.,8.5),105);
    let untouched=Mob::new(MobKind::Zombie,Vec3::new(13.5,250.,8.5),107);
    let mut bodies=vec![cow,sheep,pig,untouched];
    let mut receivers:BTreeMap<_,_>=[cow,sheep,pig].iter().map(|m|(m.id,FarmReceiver::fresh_observed(m))).collect();
    let c=receivers.get_mut(&cow.id).unwrap();
    let a=c.window.admit(2.,false);assert!(a.is_some());
    assert!(!bodies[0].hurt(2.,Vec3::ZERO));assert_eq!(bodies[0].health,8.);
    c.recent.observe(a,AdmittedSource::LocalPlayer);
    for _ in 0..20{c.active_tick();}
    let mut ground=Vec::new();let mut orbs=Vec::new();
    let draws=BTreeMap::from([
        (cow.id,DeathDraws{seed:1,observed_on_fire:false,xp_amount:Some(2)}),
        (sheep.id,DeathDraws{seed:2,observed_on_fire:false,xp_amount:None}),
    ]);
    let snapshot=|b:&[Mob]|b.iter().map(|m|(m.id,m.health.to_bits(),m.vel,m.hurt_timer.to_bits())).collect::<Vec<_>>();
    let initial=snapshot(&bodies);let before=receivers.clone();
    let mut unknown=receivers.clone();unknown.get_mut(&sheep.id).unwrap().recent=RecentPlayer::from_unknown_history();
    assert!(commit_farm_receivers(&w,Power::Ordinary,center,&mut bodies,&mut unknown,Some(&catalog),true,&draws,&items,&mut ground,&mut orbs).is_none());
    assert_eq!(snapshot(&bodies),initial);assert!(ground.is_empty()&&orbs.is_empty());
    let mut wrong=draws.clone();wrong.get_mut(&sheep.id).unwrap().xp_amount=Some(3);
    assert!(commit_farm_receivers(&w,Power::Ordinary,center,&mut bodies,&mut receivers,Some(&catalog),true,&wrong,&items,&mut ground,&mut orbs).is_none());
    assert_eq!(snapshot(&bodies),initial);assert_eq!(receivers,before);
    assert!(commit_farm_receivers(&w,Power::Ordinary,center,&mut bodies,&mut receivers,None,true,&draws,&items,&mut ground,&mut orbs).is_none());
    let filler=DroppedItem::new(ItemStack::new(&items,ITEM_RAW_BEEF,1),cow.pos,Vec3::ZERO);
    ground=vec![filler;DROP_ARCHIVE_LIMIT-1];
    assert!(commit_farm_receivers(&w,Power::Ordinary,center,&mut bodies,&mut receivers,Some(&catalog),true,&draws,&items,&mut ground,&mut orbs).is_none());
    assert_eq!(snapshot(&bodies),initial);assert_eq!(receivers,before);assert_eq!(ground.len(),DROP_ARCHIVE_LIMIT-1);
    ground.clear();
    let receipt=commit_farm_receivers(&w,Power::Ordinary,center,&mut bodies,&mut receivers,Some(&catalog),true,&draws,&items,&mut ground,&mut orbs).unwrap();
    assert_eq!(receipt.struck,vec![101,103,105]);assert_eq!(receipt.deaths,vec![101,103]);
    assert_eq!(receipt.drops,2);assert_eq!(receipt.xp_points,2);
    assert_eq!(ground.iter().map(|d|d.stack.item).collect::<Vec<_>>(),vec![ITEM_RAW_BEEF,ITEM_RAW_MUTTON]);
    assert_eq!(orbs.iter().map(|o|o.amount).collect::<Vec<_>>(),vec![1,1]);
    assert_eq!(bodies.iter().map(|m|m.id).collect::<Vec<_>>(),vec![105,107]);
    assert!(bodies[0].health>0.&&bodies[0].health<pig.health);assert_eq!(bodies[1].health,untouched.health);
    assert_eq!(receivers.keys().copied().collect::<Vec<_>>(),vec![105]);
    // A replay containing the two consumed death draws cannot mint XP
    // or damage any live body.
    let current=snapshot(&bodies);
    assert!(commit_farm_receivers(&w,Power::Ordinary,center,&mut bodies,&mut receivers,Some(&catalog),true,&draws,&items,&mut ground,&mut orbs).is_none());
    assert_eq!(snapshot(&bodies),current);assert_eq!(ground.len(),2);assert_eq!(orbs.len(),2);
    let mut off_bodies=vec![cow];let mut off_receivers=BTreeMap::from([(cow.id,FarmReceiver::fresh_observed(&cow))]);
    let mut off_ground=Vec::new();let mut off_xp=Vec::new();
    let off=commit_farm_receivers(&w,Power::Ordinary,center,&mut off_bodies,&mut off_receivers,None,false,&BTreeMap::new(),&items,&mut off_ground,&mut off_xp).unwrap();
    assert_eq!(off.deaths,vec![cow.id]);assert!(off_bodies.is_empty()&&off_receivers.is_empty()&&off_ground.is_empty()&&off_xp.is_empty());
    println!("CREEPER_GAME_FARM_TRANSACTION_OK actual_deaths=2 survivor=1 unrelated=1 unknown_atomic=1 missing_catalog_atomic=1 archive_atomic=1 source_xp2_as_1_1=1 no_uncredited_xp=1 rule_off_no_loot=1 replay_refused=1");
}

/// Optional source-only validation: uses an explicitly supplied local
/// 1.21.1 data JAR, never an automatic download or a packaged asset.
#[test]
fn creeper_game_damage_farm_local_reference_distribution(){
    use crate::{dye_palette::DyeColor,item::*,math::{Vec3,IVec3},world::World,chunk::ChunkPos,block::AIR,
        creeper_game_effect::Power,creeper_game_damage::{FarmReceiver,FarmExplosionAdmission,stage_farm_explosion}};
    let Some(path)=std::env::var_os("TECHCRAFT_FARM_REFERENCE_JAR")else{return;};
    let path=std::path::PathBuf::from(path);
    let catalog=Catalog::from_local_jar(&path).expect("actual verified source catalog");
    let mut w=World::new(73);w.ensure_chunk(ChunkPos::new(0,0));
    for x in 3..13{for z in 3..13{for y in 248..254{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let center=Vec3::new(5.5,250.,8.5);let feet=Vec3::new(8.5,250.,8.5);let items=ItemRegistry::new();
    let stage=|body:&Mob|match stage_farm_explosion(&w,Power::Ordinary,center,body,FarmReceiver::fresh_observed(body)){
        FarmExplosionAdmission::Known(s)=>s,_=>panic!("actual farm geometry refused"),
    };
    let count=|stacks:&[ItemStack],id:ItemId|stacks.iter().filter(|s|s.item==id).map(|s|u32::from(s.count)).sum::<u32>();
    for (kind,raw,cooked,min,max,byproduct) in [
        (MobKind::Cow,ITEM_RAW_BEEF,ITEM_COOKED_BEEF,1,3,Some((ITEM_LEATHER,2))),
        (MobKind::Pig,ITEM_RAW_PORK,ITEM_COOKED_PORK,1,3,None),
        (MobKind::Chicken,ITEM_RAW_CHICKEN,ITEM_COOKED_CHICKEN,1,1,Some((ITEM_FEATHER,2))),
    ]{
        let body=Mob::new(kind,feet,101);let s=stage(&body);let mut seen=std::collections::BTreeSet::new();
        for seed in 0..256{
            let dry=catalog.roll_death(&s,Some(false),&items,seed).unwrap();
            let hot=catalog.roll_death(&s,Some(true),&items,seed).unwrap();
            let m=count(&dry,raw);assert!((min..=max).contains(&m));
            assert_eq!(count(&hot,cooked),m);assert_eq!(count(&dry,cooked),0);assert_eq!(count(&hot,raw),0);
            if let Some((id,cap))=byproduct{assert!(count(&dry,id)<=cap);assert_eq!(count(&dry,id),count(&hot,id));}
            assert!(dry.iter().all(|x|x.item==raw||byproduct.is_some_and(|(id,_)|x.item==id)));
            assert!(hot.iter().all(|x|x.item==cooked||byproduct.is_some_and(|(id,_)|x.item==id)));
            seen.insert(m);
        }
        assert_eq!(seen,(min..=max).collect(),"actual reference meat ranges");
    }
    for color in DyeColor::ALL{
        let mut sheep=Mob::new(MobKind::Sheep,feet,103);sheep.restore_wool_color(color);
        let s=stage(&sheep);
        for seed in 0..64{
            let dry=catalog.roll_death(&s,Some(false),&items,seed).unwrap();
            assert_eq!(count(&dry,color.wool()),1);
            assert!((1..=2).contains(&count(&dry,ITEM_RAW_MUTTON)));
            assert!(dry.iter().all(|x|x.item==color.wool()||x.item==ITEM_RAW_MUTTON));
        }
        sheep.restore_sheared(true);let s=stage(&sheep);
        let dry=catalog.roll_death(&s,Some(false),&items,7).unwrap();
        assert!(dry.iter().all(|x|x.item==ITEM_RAW_MUTTON));
        assert!((1..=2).contains(&count(&dry,ITEM_RAW_MUTTON)));
    }
    println!("CREEPER_GAME_FARM_REFERENCE_OK local_digest21=1 actual_sources=3 source_sheep16=1 cold_hot=1 no_looting=1 bounded_distribution=1 no_original_data_embedded=1");
}

#[cfg(feature="qa-creeper-farm-terminal")]
pub(crate) fn signed_process_fixture()->Result<Catalog,String>{
    let rows=vec![
        ("entities/cow".to_owned(),br#"{"type":"minecraft:entity","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:beef"}]}]}"#.to_vec()),
        ("entities/sheep".to_owned(),br#"{"type":"minecraft:entity","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:mutton"}]}]}"#.to_vec()),
    ];
    let owned:Vec<_>=rows.iter().map(|(k,b)|(k.clone(),crate::updater::sha256_hex(b))).collect();
    let expected:Vec<_>=owned.iter().map(|(k,v)|(k.as_str(),v.as_str())).collect();
    Catalog::from_rows(rows,&expected)
}

#[cfg(all(test,feature="qa-creeper-juvenile-farm-death"))]
#[test]
fn creeper_game_damage_juvenile_actual_receiver_deaths_no_loot_or_xp_draws(){
    use std::collections::BTreeMap;
    use crate::{math::{Vec3,IVec3},world::World,chunk::ChunkPos,block::{AIR,STONE},
        creeper_game_effect::Power,creeper_game_damage::{FarmReceiver,RecentPlayer,AdmittedSource,FarmExplosionAdmission,stage_farm_explosion}};
    let mut w=World::new(91);w.ensure_chunk(ChunkPos::new(0,0));
    for x in 0..16{for z in 0..16{w.set_block_quiet(IVec3::new(x,249,z),STONE);
        for y in 250..255{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let center=Vec3::new(5.5,250.,8.5);let feet=Vec3::new(7.5,250.,8.5);
    let kinds=[MobKind::Cow,MobKind::Sheep,MobKind::Pig,MobKind::Chicken,MobKind::Rabbit];
    let mut bodies:Vec<_>=kinds.into_iter().enumerate().map(|(n,k)|{
        let mut m=Mob::new(k,feet,201+2*n as u64);m.make_juvenile();assert!(m.select_source_farm_dimensions());m
    }).collect();
    let mut far=Mob::new(MobKind::Pig,Vec3::new(11.3,250.,8.5),211);far.make_juvenile();assert!(far.select_source_farm_dimensions());
    bodies.push(far);
    let mut receivers:BTreeMap<_,_>=bodies.iter().map(|m|(m.id,FarmReceiver::fresh_observed(m))).collect();
    let first=receivers.get_mut(&201).unwrap();let hit=first.window.admit(1.,false);first.recent.observe(hit,AdmittedSource::LocalPlayer);
    bodies[0].health-=1.;
    receivers.get_mut(&203).unwrap().recent=RecentPlayer::from_unknown_history();
    for body in &bodies[..5]{
        match stage_farm_explosion(&w,Power::Ordinary,center,body,receivers[&body.id]){
            FarmExplosionAdmission::Known(s)=>{
                assert!(s.hit.receipt.died);let death=s.death.unwrap();
                assert!(!death.loot_eligible&&!death.player_xp_credit_eligible&&!death.recent_player_loot);
                assert_eq!(s.hit.body.health,0.);
            }
            other=>panic!("actual juvenile body not admitted: {other:?}")
        }
    }
    let mut ground=Vec::new();let mut xp=Vec::new();let items=ItemRegistry::new();
    let mut invalid=BTreeMap::new();
    invalid.insert(201,DeathDraws{seed:1,observed_on_fire:false,xp_amount:Some(1)});
    let original=bodies.iter().map(|m|(m.id,m.health,m.vel)).collect::<Vec<_>>();let before=receivers.clone();
    assert!(commit_farm_receivers(&w,Power::Ordinary,center,&mut bodies,&mut receivers,None,true,&invalid,&items,&mut ground,&mut xp).is_none());
    assert_eq!(bodies.iter().map(|m|(m.id,m.health,m.vel)).collect::<Vec<_>>(),original);assert_eq!(receivers,before);
    let receipt=commit_farm_receivers(&w,Power::Ordinary,center,&mut bodies,&mut receivers,None,true,&BTreeMap::new(),&items,&mut ground,&mut xp).unwrap();
    assert_eq!(receipt.deaths,vec![201,203,205,207,209]);assert_eq!(receipt.struck,vec![201,203,205,207,209,211]);
    assert_eq!(receipt.drops,0);assert_eq!(receipt.xp_points,0);assert!(ground.is_empty()&&xp.is_empty());
    assert_eq!(bodies.len(),1);assert_eq!(bodies[0].id,211);assert!(bodies[0].health>0.&&bodies[0].health<far.health);
    assert_eq!(receivers.keys().copied().collect::<Vec<_>>(),vec![211]);
    println!("CREEPER_JUVENILE_FARM_DEATH_OK five_actual_bodies=1 survivor=1 known_credit_no_xp=1 unknown_credit_irrelevant=1 zero_loot_draws=1 extra_draw_atomic_refusal=1");
}
