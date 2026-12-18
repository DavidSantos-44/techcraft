use jogo_voxel::item::*;
use jogo_voxel::vanilla_data::{recipe_discovery::RecipeDiscoveries,TagBake,ResolvedTag};
use std::collections::{BTreeSet,HashSet};

#[test]
fn criterios_do_jar_usam_tags_limites_e_progresso_entre_eventos() {
    let data=br##"{"criteria":{
        "tem_madeira":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":"#minecraft:toras_teste","count":{"min":2}}]}},
        "tem_ferro":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":["minecraft:ferro_teste"]}]}},
        "ja_tem":{"trigger":"minecraft:recipe_unlocked","conditions":{"recipe":"minecraft:receita_teste"}}
        },"requirements":[["tem_madeira","ja_tem"],["tem_ferro","ja_tem"]],
        "rewards":{"recipes":["minecraft:receita_teste"]}}"##;
    let mut tags=TagBake::default();
    tags.by_key.insert("item/toras_teste".to_string(),ResolvedTag {
        items:HashSet::from([ITEM_LOG,ITEM_SPRUCE_LOG]), ..Default::default()
    });
    let mut rule=RecipeDiscoveries::from_local(data,&tags,|id|
        (id=="minecraft:ferro_teste").then_some(ITEM_IRON_INGOT)).unwrap();
    let r=ItemRegistry::new();
    let mut inv=Inventory::new();
    let mut known=BTreeSet::new();
    inv.slots[0]=Some(ItemStack::new(&r,ITEM_SPRUCE_LOG,1));
    assert!(rule.observe(&inv,&known).is_empty());
    inv.slots[0]=Some(ItemStack::new(&r,ITEM_SPRUCE_LOG,2));
    assert!(rule.observe(&inv,&known).is_empty());
    inv.slots[0]=Some(ItemStack::new(&r,ITEM_IRON_INGOT,1));
    assert_eq!(rule.observe(&inv,&known),vec!["minecraft:receita_teste"]);
    known.insert("minecraft:receita_teste".to_string());
    assert!(rule.observe(&inv,&known).is_empty());
}

#[test]
fn criterio_nao_suportado_nao_vira_passe_livre() {
    let data=br#"{"criteria":{"x":{"trigger":"minecraft:impossible","conditions":{}}},
        "requirements":[["x"]],"rewards":{"recipes":["minecraft:receita_teste"]}}"#;
    let mut rule=RecipeDiscoveries::from_local(data,&TagBake::default(),|_|None).unwrap();
    assert!(rule.observe(&Inventory::new(),&BTreeSet::new()).is_empty());
    let bad=br#"{"criteria":{"x":{"trigger":"minecraft:impossible","conditions":{}}},
        "requirements":[["inexistente"]],"rewards":{"recipes":["minecraft:receita_teste"]}}"#;
    assert!(RecipeDiscoveries::from_local(bad,&TagBake::default(),|_|None).is_none());
}

#[test]
fn loader_recupera_criterio_do_diretorio_local_e_ignora_avanco_sem_receita() {
    let dir=std::env::temp_dir().join(format!("techcraft-descoberta-{}",std::process::id()));
    let recipe=dir.join("data/minecraft/advancement/recipes/blocos/teste.json");
    let other=dir.join("data/minecraft/advancement/historia/teste.json");
    let data=br#"{"criteria":{"tem_tabua":{"trigger":"minecraft:inventory_changed",
        "conditions":{"items":[{"items":"minecraft:oak_planks"}]}}},
        "requirements":[["tem_tabua"]],"rewards":{"recipes":["minecraft:receita_teste"]}}"#;
    for f in [&recipe,&other] {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f,data).unwrap();
    }
    let loaded=jogo_voxel::vanilla_data::load_from_path(&dir).unwrap();
    assert_eq!(loaded.recipe_discoveries.len(),1);
    let (key,rule)=&loaded.recipe_discoveries[0];
    assert_eq!(key,"minecraft:recipes/blocos/teste");
    let r=ItemRegistry::new();
    let mut inv=Inventory::new();
    inv.slots[0]=Some(ItemStack::new(&r,ITEM_PLANKS,1));
    assert_eq!(rule.clone().observe(&inv,&BTreeSet::new()),vec!["minecraft:receita_teste"]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn restaurar_progresso_por_nome_resiste_a_ordem_diferente_e_nao_repete_recompensa() {
    let criteria=[
        r#""a":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":"minecraft:oak_planks"}]}}"#,
        r#""b":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":"minecraft:stick"}]}}"#,
    ];
    let json=|first:usize|format!(r#"{{"criteria":{{{},{}}},"requirements":[["a"],["b"]],
        "rewards":{{"recipes":["minecraft:receita_teste"]}}}}"#,criteria[first],criteria[1-first]);
    let tags=TagBake::default();
    let parse=|first|RecipeDiscoveries::from_local(json(first).as_bytes(),&tags,|name|match name {
        "minecraft:oak_planks"=>Some(ITEM_PLANKS),
        "minecraft:stick"=>Some(ITEM_STICK),
        _=>None,
    }).unwrap();
    let mut previous=parse(0);
    let r=ItemRegistry::new();
    let mut inv=Inventory::new();
    inv.slots[0]=Some(ItemStack::new(&r,ITEM_PLANKS,1));
    assert!(previous.observe(&inv,&BTreeSet::new()).is_empty());
    let state=previous.progress_keys();
    assert_eq!(state,BTreeSet::from(["a".to_string()]));
    let mut restored=parse(1);
    restored.restore_progress(&state);
    inv.slots[0]=Some(ItemStack::new(&r,ITEM_STICK,1));
    assert_eq!(restored.observe(&inv,&BTreeSet::new()),vec!["minecraft:receita_teste"]);
    let mut again=parse(1);
    again.restore_progress(&restored.progress_keys());
    assert!(again.observe(&inv,&BTreeSet::from(["minecraft:receita_teste".to_string()])).is_empty());
}

#[test]
fn blob_do_progresso_reabre_sem_indices_e_recusa_corrupcao() {
    use jogo_voxel::vanilla_data::recipe_discovery::DiscoverySave;
    let save=DiscoverySave {
        known:BTreeSet::from(["minecraft:receita_teste".into()]),
        criteria:std::collections::BTreeMap::from([("minecraft:recipes/blocos/teste".into(),
            BTreeSet::from(["tem_item".into()]))]),
    };
    let bytes=save.encode().unwrap();
    assert_eq!(DiscoverySave::decode(&bytes),Some(save.clone()));
    for i in 0..bytes.len() { assert!(DiscoverySave::decode(&bytes[..i]).is_none()); }
    let mut extra=bytes.clone();
    extra.push(0);
    assert!(DiscoverySave::decode(&extra).is_none());
    assert_eq!(DiscoverySave::decode(&[0,0,0,0]),Some(DiscoverySave::default()));
    let mut invalid=save;
    invalid.known.insert("minecraft:../../nao".into());
    assert!(invalid.encode().is_none());
}
