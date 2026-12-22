#![cfg(feature="experimental-jukebox-loot")]
// Fixtures de autoria própria: não copiam a loot table ou listas Mojang.
use jogo_voxel::{
    item::{ItemRegistry,ITEM_GUNPOWDER,ItemId},jukebox::{disc_id,disc_name},
    math::Vec3,mobs::{Mob,MobKind},vanilla_data::{VanillaData,load_from_path},
    vanilla_loot::{LootActor,LootContext,LootDamageCause},
};
use std::{path::{Path,PathBuf},time::{SystemTime,UNIX_EPOCH},collections::HashMap};

struct Scratch(PathBuf);
impl Scratch{
    fn new()->Self{
        static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
        let serial=NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        let p=std::env::temp_dir().join(format!("tc-disc-loot-{}-{}-{serial}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        // Recusar colisão, nunca compartilhar diretório entre testes.
        std::fs::create_dir(&p).unwrap();Self(p)
    }
    fn write(&self,path:&str,data:&str){
        let p=self.0.join(Path::new(path));std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p,data).unwrap();
    }
}
impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}

const ACTOR_TAG:&str=r##"{"values":["minecraft:skeleton","#minecraft:qa_extra",{"id":"#minecraft:qa_optional_absent","required":false}]}"##;
const DISC_TAG:&str=r##"{"values":["minecraft:music_disc_cat","#minecraft:qa_more"]}"##;
fn fixture(condition:&str,entity_tag:&str,item_tag:&str,entries:&str)->VanillaData{
    let dir=Scratch::new();
    dir.write("data/minecraft/tags/entity_type/qa_attackers.json",entity_tag);
    dir.write("data/minecraft/tags/entity_type/qa_extra.json",r#"{"values":["minecraft:stray","minecraft:bogged"]}"#);
    dir.write("data/minecraft/tags/item/qa_discs.json",item_tag);
    dir.write("data/minecraft/tags/item/qa_more.json",r#"{"values":["minecraft:music_disc_13","minecraft:music_disc_blocks"]}"#);
    let loot=format!(r#"{{"type":"minecraft:entity","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:gunpowder"}}]}},
        {{"rolls":1,"conditions":[{condition}],"entries":[{entries}]}}]}}"#);
    dir.write("data/minecraft/loot_table/entities/creeper.json",&loot);
    load_from_path(&dir.0).unwrap()
}
const ATTACKER:&str=r##"{"condition":"minecraft:entity_properties","entity":"attacker","predicate":{"type":"#minecraft:qa_attackers"}}"##;
const EXPANDED:&str=r#"{"type":"minecraft:tag","expand":true,"name":"minecraft:qa_discs"}"#;
const DAMAGE:&str=r##"{"condition":"minecraft:damage_source_properties","predicate":{"source_entity":{"type":"#minecraft:qa_attackers"},"direct_entity":{"type":"minecraft:arrow"}}}"##;
fn source(attacker:Option<LootActor>,direct:Option<LootActor>)->LootDamageCause{LootDamageCause{attacker,direct}}
fn skeleton()->LootDamageCause{source(Some(LootActor::Mob(MobKind::Skeleton)),Some(LootActor::Arrow))}
fn disc_ids()->[ItemId;3]{["cat","13","blocks"].map(|name|disc_id(name).unwrap())}

#[test]
fn loot_mob_causa_tag_local_sem_credito_ou_lista_fixa(){
    let reg=ItemRegistry::new();let data=fixture(ATTACKER,ACTOR_TAG,DISC_TAG,EXPANDED);
    assert!(data.mob_loot(MobKind::Creeper).is_some(),"tag/predicate local não convertidos");
    let tag=data.tags.get("entity_type","qa_attackers").unwrap();
    assert!(!tag.incomplete);assert!(tag.raw_ids.contains("skeleton"));
    // Stray/bogged ainda não mapeados; a regra retém seus ids crus,
    // não rejeita toda tag nem os converte em Skeleton artificial.
    assert!(tag.raw_ids.contains("stray")&&tag.raw_ids.contains("bogged"));
    let expected=disc_ids();let mut counts=HashMap::new();
    for seed in 1..=256{
        let mut mob=Mob::new(MobKind::Creeper,Vec3::new(0.,160.,0.),seed);
        let (drops,xp)=mob.death_loot_with_cause(Some(&data),&reg,false,skeleton());
        assert_eq!(xp,0);
        assert_eq!(drops.iter().filter(|s|s.item==ITEM_GUNPOWDER).map(|s|s.count as u32).sum::<u32>(),1);
        let discs:Vec<_>=drops.iter().filter(|s|disc_name(s.item).is_some()).collect();
        assert_eq!(discs.len(),1);assert_eq!(discs[0].count,1);assert!(expected.contains(&discs[0].item));
        *counts.entry(discs[0].item).or_insert(0usize)+=1;
    }
    assert_eq!(counts.len(),3);
    let controls=[
        (source(Some(LootActor::Player),Some(LootActor::Arrow)),true),
        (LootDamageCause::default(),false),
        (source(Some(LootActor::Mob(MobKind::Zombie)),None),false),
        (source(None,Some(LootActor::Arrow)),false),
    ];
    for (cause,credit) in controls{
        for seed in 1..=32{
            let mut mob=Mob::new(MobKind::Creeper,Vec3::new(0.,160.,0.),seed);
            let (drops,xp)=mob.death_loot_with_cause(Some(&data),&reg,credit,cause);
            assert!(drops.iter().all(|s|disc_name(s.item).is_none()));
            assert_eq!(drops.iter().filter(|s|s.item==ITEM_GUNPOWDER).map(|s|s.count as u32).sum::<u32>(),1);
            if !credit{assert_eq!(xp,0);}
        }
    }
    println!("JUKEBOX_LOOT_CAUSE_OK skeleton=256 discs_each=1 tag_members=3 controls=128 xp_nonplayer=0 fixture_only=1");
}

#[test]
fn loot_fonte_e_entidade_direta_distintas(){
    let reg=ItemRegistry::new();let data=fixture(DAMAGE,ACTOR_TAG,DISC_TAG,EXPANDED);
    let table=data.mob_loot(MobKind::Creeper).unwrap();
    for (cause,discs) in [
        (skeleton(),1),
        (source(Some(LootActor::Mob(MobKind::Skeleton)),None),0),
        (source(Some(LootActor::Mob(MobKind::Skeleton)),Some(LootActor::Player)),0),
        (source(Some(LootActor::Player),Some(LootActor::Arrow)),0),
        (source(None,Some(LootActor::Arrow)),0),
    ]{
        let mut c=LootContext::new(17);
        c.has_entity=true; // Mesmo um indicador legado true não inventa tipo.
        c.damage=cause;
        let drops=data.roll_loot(table,&c,&reg);
        assert_eq!(drops.iter().filter(|s|disc_name(s.item).is_some()).count(),discs);
    }
    // A regra vem da estrutura local: predicate só de atacante não
    // ganha exigência artificial de flecha/direto.
    let attack_only=fixture(ATTACKER,ACTOR_TAG,DISC_TAG,EXPANDED);
    let mut c=LootContext::new(20);
    c.damage=source(Some(LootActor::Mob(MobKind::Skeleton)),None);
    assert_eq!(attack_only.roll_loot(attack_only.mob_loot(MobKind::Creeper).unwrap(),&c,&reg).iter().filter(|s|disc_name(s.item).is_some()).count(),1);
    let list=fixture(r#"{"condition":"minecraft:entity_properties","entity":"attacker","predicate":{"type":["minecraft:skeleton","minecraft:wither_skeleton"]}}"#,ACTOR_TAG,DISC_TAG,EXPANDED);
    c.damage=source(Some(LootActor::Mob(MobKind::WitherSkeleton)),None);
    assert_eq!(list.roll_loot(list.mob_loot(MobKind::Creeper).unwrap(),&c,&reg).iter().filter(|s|disc_name(s.item).is_some()).count(),1);
    println!("JUKEBOX_LOOT_DAMAGE_OK skeleton_arrow=1 negatives=4 distinct_direct=1 attacker_only=1 list=1");
}

#[test]
fn loot_tags_expandidas_pesos_e_todas_sem_expandir(){
    let reg=ItemRegistry::new();
    let both=format!(r#"{EXPANDED},{{"type":"minecraft:item","name":"minecraft:music_disc_ward"}}"#);
    let data=fixture(ATTACKER,ACTOR_TAG,DISC_TAG,&both);
    let table=data.mob_loot(MobKind::Creeper).unwrap();
    let mut counts=HashMap::new();
    for seed in 0..4096{
        let mut c=LootContext::new(seed);c.damage=skeleton();
        let drops=data.roll_loot(table,&c,&reg);
        let discs:Vec<_>=drops.iter().filter(|s|disc_name(s.item).is_some()).collect();
        assert_eq!(discs.len(),1);
        *counts.entry(discs[0].item).or_insert(0usize)+=1;
    }
    assert_eq!(counts.len(),4);
    for n in counts.values(){assert!((800..=1250).contains(n),"probabilidade de membro expandido {n}");}
    let all=fixture(ATTACKER,ACTOR_TAG,DISC_TAG,r#"{"type":"minecraft:tag","expand":false,"name":"minecraft:qa_discs"}"#);
    let mut c=LootContext::new(1);c.damage=skeleton();
    let drops=all.roll_loot(all.mob_loot(MobKind::Creeper).unwrap(),&c,&reg);
    assert_eq!(drops.iter().filter(|s|disc_name(s.item).is_some()).count(),3);
    assert!(disc_ids().into_iter().all(|id|drops.iter().any(|s|s.item==id&&s.count==1)));
    println!("JUKEBOX_LOOT_EXPAND_OK rolls=4096 equal_members=4 unexpanded=3");
}

#[test]
fn loot_tag_incompleta_ou_item_sem_equivalente_nega_tabela(){
    let reg=ItemRegistry::new();
    let bad=[
        (r##"{"values":["minecraft:skeleton","#minecraft:qa_missing"]}"##,DISC_TAG),
        (r##"{"values":["minecraft:skeleton","#minecraft:qa_attackers"]}"##,DISC_TAG),
        (ACTOR_TAG,r#"{"values":["minecraft:music_disc_cat","minecraft:unknown_disc_qa"]}"#),
        (ACTOR_TAG,r##"{"values":["minecraft:music_disc_cat","#minecraft:qa_discs"]}"##),
    ];
    for (case,(entity,item)) in bad.into_iter().enumerate(){
        let data=fixture(ATTACKER,entity,item,EXPANDED);
        let et=data.tags.get("entity_type","qa_attackers").unwrap();
        let it=data.tags.get("item","qa_discs").unwrap();
        assert!(data.mob_loot(MobKind::Creeper).is_none(),
            "case={case} entity_incomplete={} entity_unmapped={} item_incomplete={} item_unmapped={} entity_ids={:?} item_ids={:?}",
            et.incomplete,et.unmapped,it.incomplete,it.unmapped,et.raw_ids,it.raw_ids);
        let mut mob=Mob::new(MobKind::Creeper,Vec3::new(0.,160.,0.),7);
        let (drops,xp)=mob.death_loot_with_cause(Some(&data),&reg,false,skeleton());
        assert_eq!(xp,0);assert!(drops.iter().all(|s|disc_name(s.item).is_none()));
    }
    // Ausência de instalação local também não cria disco procedural.
    let mut mob=Mob::new(MobKind::Creeper,Vec3::new(0.,160.,0.),9);
    let (drops,xp)=mob.death_loot_with_cause(None,&reg,false,skeleton());
    assert_eq!(xp,0);assert!(drops.iter().all(|s|disc_name(s.item).is_none()));
    println!("JUKEBOX_LOOT_FAIL_CLOSED_OK invalid=4 no_installation=1 fallback_disc=0");
}

#[test]
#[ignore = "requer JAR Java 1.21.1 já instalado, TECHCRAFT_TEST_JUKEBOX_JAR"]
fn loot_disco_auditoria_data_pack_local_1211(){
    let path=PathBuf::from(std::env::var_os("TECHCRAFT_TEST_JUKEBOX_JAR").expect("informe caminho de JAR local já existente"));
    assert!(path.is_file(),"arquivo local ausente; este teste nunca baixa recursos");
    let data=load_from_path(&path).expect("dados locais inválidos");
    let tag=data.tags.get("item","creeper_drop_music_discs").expect("tag 1.21.1 ausente");
    assert!(!tag.incomplete&&tag.unmapped==0&&!tag.items.is_empty(),"tag de discos não resolvida por inteiro");
    let table=data.mob_loot(MobKind::Creeper).unwrap_or_else(||panic!("loot de creeper não convertido; motivos {:?}",data.loot.fallback_reasons));
    let registry=ItemRegistry::new();
    for seed in 0..256{
        let mut context=LootContext::new(seed);context.damage=skeleton();
        let stacks=data.roll_loot(table,&context,&registry);
        let discs:Vec<_>=stacks.iter().filter(|s|disc_name(s.item).is_some()).collect();
        assert_eq!(discs.len(),1,"seed {seed}");assert_eq!(discs[0].count,1);assert!(tag.items.contains(&discs[0].item));
        for damage in [LootDamageCause::default(),source(Some(LootActor::Player),Some(LootActor::Arrow))]{
            context.damage=damage;
            let stacks=data.roll_loot(table,&context,&registry);
            assert!(stacks.iter().all(|s|disc_name(s.item).is_none()),"seed {seed}");
        }
    }
    println!("JUKEBOX_LOOT_LOCAL_REAL_OK tag_members={} skeleton=256 controls=512",tag.items.len());
}
