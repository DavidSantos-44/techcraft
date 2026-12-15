use jogo_voxel::{
    enchant::AnvilState,
    experience::Experience,
    item::{Inventory,ItemName,ItemRegistry,ItemStack,ITEM_PAPER},
};
fn paper(r:&ItemRegistry,count:u8,name:Option<&str>)->ItemStack {
    let mut p=ItemStack::new(r,ITEM_PAPER,count);
    p.name=name.map(|s|ItemName::new(s).unwrap());p
}

#[test]
fn bigorna_real_permite_renomear_pilha_de_papel() {
    let r=ItemRegistry::new();
    let mut xp=Experience::new();
    xp.add(7);
    let mut a=AnvilState {
        left:Some(paper(&r,3,None)),rename:"Mapa da vila".into(),..AnvilState::new()
    };
    let result=a.apply(&mut xp,false,&r);
    assert_eq!(result,Some(paper(&r,3,Some("Mapa da vila"))));
    assert_eq!(xp.level,0);
    assert!(a.left.is_none());
}

#[test]
fn clique_real_nao_apaga_nome_ou_renomeia_papel_ao_empilhar() {
    let r=ItemRegistry::new();
    let a=paper(&r,3,Some("Mapa da vila"));
    let b=paper(&r,5,None);
    let mut i=Inventory::new();
    for right in [false,true] {
        i.slots[0]=Some(b);
        let cursor=i.click_slot(0,Some(a),right,&r);
        assert_eq!((i.slots[0],cursor),(Some(a),Some(b)));
    }
}

#[test]
fn nomes_identicos_fundem_e_bau_e_grade_mantem_componentes() {
    use jogo_voxel::{crafting::CraftingGrid,item::click_stack_slot,storage::ChestState};
    let r=ItemRegistry::new();
    let a=paper(&r,3,Some("mapa"));
    let b=paper(&r,5,Some("rota"));
    for right in [false,true] {
        let mut chest=ChestState::new();
        chest.slots[0]=Some(a);
        let cursor=chest.click_slot(0,Some(b),right,&r);
        assert_eq!((chest.slots[0],cursor),(Some(b),Some(a)));
        let mut grid=CraftingGrid::new(2,2);
        grid.cells[0]=Some(a);
        let cursor=click_stack_slot(&mut grid.cells[0],Some(b),right,&r);
        assert_eq!((grid.cells[0],cursor),(Some(b),Some(a)));
    }
    let mut i=Inventory::new();
    i.slots[0]=Some(a);
    assert_eq!(i.click_slot(0,Some(a),false,&r),None);
    assert_eq!(i.slots[0],Some(paper(&r,6,Some("mapa"))));
    assert_eq!(i.click_slot(0,Some(a),true,&r),Some(paper(&r,2,Some("mapa"))));
    assert_eq!(i.slots[0],Some(paper(&r,7,Some("mapa"))));
    i.slots[0]=Some(paper(&r,64,Some("mapa")));
    assert_eq!(i.click_slot(0,Some(a),false,&r),Some(a));
    assert_eq!(i.slots[0].unwrap().count,64);
    assert_eq!(i.add(paper(&r,10,Some("mapa")),&r),None);
    assert_eq!(i.slots[1],Some(paper(&r,10,Some("mapa"))));
    assert_eq!(i.add(a,&r),None);
    assert_eq!(i.slots[1],Some(paper(&r,13,Some("mapa"))));
}

#[test]
fn nome_igual_na_bigorna_nao_duplica_nem_cobra() {
    let r=ItemRegistry::new();
    let mut xp=Experience::new();
    xp.add(7);
    let left=paper(&r,64,Some("mapa"));
    let mut a=AnvilState {
        left:Some(left),rename:"mapa".into(),..AnvilState::new()
    };
    assert!(a.apply(&mut xp,false,&r).is_none());
    assert_eq!(xp.level,1);
    assert_eq!(a.left,Some(left));
    a.rename="rota".into();
    assert_eq!(a.preview(&r).unwrap().level_cost,1);
    assert_eq!(a.apply(&mut xp,false,&r),Some(paper(&r,64,Some("rota"))));
    assert_eq!(xp.level,0);
    assert!(a.left.is_none());
}

#[test]
fn slot_de_saida_nunca_aceita_deposito_e_so_retira_o_que_cabe() {
    use jogo_voxel::item::{take_result_slot,ITEM_COOKED_BEEF};
    let r=ItemRegistry::new();
    let stack=|count| ItemStack::new(&r,ITEM_COOKED_BEEF,count);
    for right in [false,true] {
        let mut out=None;
        assert_eq!(take_result_slot(&mut out,Some(stack(2)),right,&r),Some(stack(2)));
        assert!(out.is_none());
        out=Some(stack(3));
        let named=ItemStack { name:ItemName::new("janta"), ..stack(2) };
        assert_eq!(take_result_slot(&mut out,Some(named),right,&r),Some(named));
        assert_eq!(out,Some(stack(3)));
        assert_eq!(take_result_slot(&mut out,Some(stack(63)),right,&r),Some(stack(64)));
        assert_eq!(out,Some(stack(2)));
    }
    let mut out=Some(stack(5));
    assert_eq!(take_result_slot(&mut out,None,true,&r),Some(stack(3)));
    assert_eq!(out,Some(stack(2)));
    assert_eq!(take_result_slot(&mut out,None,false,&r),Some(stack(2)));
    assert!(out.is_none());
}

#[test]
fn nome_padrao_exibido_nao_cria_nome_personalizado_nem_cobra() {
    use jogo_voxel::item::ITEM_GLASS;
    let r=ItemRegistry::new();
    for (id,text) in [(ITEM_PAPER,"Papel"),(ITEM_PAPER,"PAPEL"),(ITEM_GLASS,"VIDRO")] {
        let mut xp=Experience::new();
        xp.add(7);
        let left=ItemStack::new(&r,id,3);
        let mut a=AnvilState {
            left:Some(left),rename:text.into(),..AnvilState::new()
        };
        assert!(a.preview(&r).is_none());
        assert!(a.apply(&mut xp,false,&r).is_none());
        assert_eq!(xp.level,1);
        assert_eq!(a.left,Some(left));
    }
}
