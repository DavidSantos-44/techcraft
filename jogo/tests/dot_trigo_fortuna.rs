use jogo_voxel::{
    block::{wheat_block,BlockRegistry},
    enchant::Enchantment,
    item::{ItemRegistry,ItemStack,ITEM_IRON_HOE,ITEM_SEEDS,ITEM_WHEAT},
    math::IVec3,
    survival::block_drops_with,
    vanilla_data::{load_from_path,VanillaData},
};
fn count(drops:&[ItemStack],item:jogo_voxel::item::ItemId)->u32 {
    drops.iter().filter(|stack|stack.item==item).map(|stack|u32::from(stack.count)).sum()
}
fn hoe(r:&ItemRegistry,level:u8)->ItemStack {
    let mut tool=ItemStack::new(r,ITEM_IRON_HOE,1);
    if level>0 {tool.enchants.set(Enchantment::Fortune,level);}
    tool
}
fn totals(data:Option<&VanillaData>)->[u32;4] {
    let r=ItemRegistry::new();
    let blocks=BlockRegistry::new();
    let mature=wheat_block(3);
    let immature=wheat_block(2);
    let mut totals=[0;4];
    for n in 0..4096 {
        let pos=IVec3::new(n%64-32,81,n/64-32);
        let mut last=0;
        for level in 0..=3 {
            let held=Some(hoe(&r,level));
            let grown=block_drops_with(data,mature,blocks.get(mature),pos,held,&r,None,true);
            let green=block_drops_with(data,immature,blocks.get(immature),pos,held,&r,None,true);
            assert_eq!(count(&grown,ITEM_WHEAT),1);
            if level==0 {
                assert_eq!(block_drops_with(data,mature,blocks.get(mature),pos,None,&r,None,true),grown);
            }
            assert_eq!((count(&green,ITEM_WHEAT),count(&green,ITEM_SEEDS)),(0,1));
            let seeds=count(&grown,ITEM_SEEDS);
            assert!((1..=4+u32::from(level)).contains(&seeds));
            assert!(seeds>=last);
            last=seeds;
            totals[level as usize]+=seeds;
        }
    }
    totals
}

fn assert_distribution(total:[u32;4]) {
    for (level,sum) in total.into_iter().enumerate() {
        let expected=1.+(3.+level as f64)*0.571_428_6;
        assert!((sum as f64/4096.-expected).abs()<0.065,
            "média nível {level} {sum}/4096 difere do contrato {expected}");
    }
}

#[test]
fn fallback_de_colheita_aplica_fortuna_as_sementes_nao_ao_grao() {
    let total=totals(None);
    eprintln!("fallback: {total:?}");
    assert!(total[3]>total[0],"Fortuna III igual à enxada comum: {total:?}");
    assert_distribution(total);
}

#[test]
fn loot_carregado_de_trigo_usa_tres_tentativas_base_mesmo_sem_fortuna() {
    // Fixture inteiramente nossa no formato público: três pools
    // independentes, em vez do alternatives da tabela do jogo.
    let root=std::env::temp_dir().join(format!("tc-trigo-fortuna-mock-{}",std::process::id()));
    let path=root.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&path).unwrap();
    let age7=r#"{ "condition":"minecraft:block_state_property","block":"minecraft:wheat","properties":{"age":"7"} }"#;
    let synth=format!(r#"{{
      "type":"minecraft:block","functions":[{{"function":"minecraft:explosion_decay"}}],"pools":[
        {{"rolls":1,"conditions":[{age7}],"entries":[{{"type":"minecraft:item","name":"minecraft:wheat"}}]}},
        {{"rolls":1,"conditions":[{{"condition":"minecraft:inverted","term":{age7}}}],"entries":[{{"type":"minecraft:item","name":"minecraft:wheat_seeds"}}]}},
        {{"rolls":1,"conditions":[{age7}],"entries":[{{"type":"minecraft:item","name":"minecraft:wheat_seeds","functions":[
         {{"function":"minecraft:apply_bonus","enchantment":"minecraft:fortune","formula":"minecraft:binomial_with_bonus_count","parameters":{{"probability":0.5714286,"extra":3}}}}
        ]}}]}}
      ]
    }}"#);
    std::fs::write(path.join("wheat.json"),synth).unwrap();
    let loaded=load_from_path(&root);
    std::fs::remove_dir_all(&root).unwrap();
    let data=loaded.expect("fixture sintética convertida");
    assert!(data.block_loot(wheat_block(3)).is_some(),"precisa usar caminho importado, não fallback");
    let total=totals(Some(&data));
    eprintln!("importado: {total:?}");
    assert!(total[0]>4096,"faltaram as três chances-base: {total:?}");
    assert_distribution(total);
    for (asset,bare) in total.into_iter().zip(totals(None)) {
        assert!((f64::from(asset)-f64::from(bare)).abs()/4096.<0.075);
    }
    let r=ItemRegistry::new();
    let b=BlockRegistry::new();
    for n in 0..64 {
        let p=IVec3::new(n,81,9);
        let id=wheat_block(3);
        let destroyed=block_drops_with(Some(&data),id,b.get(id),p,None,&r,Some(1.),false);
        assert_eq!((count(&destroyed,ITEM_WHEAT),count(&destroyed,ITEM_SEEDS)),(1,1));
        assert!(block_drops_with(None,id,b.get(id),p,None,&r,Some(1.),false).is_empty());
    }
}
