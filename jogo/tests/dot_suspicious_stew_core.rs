#[test]
fn ordinary_registry_and_mushroom_recipe_remain_untouched(){
    use jogo_voxel::{item::{ItemRegistry,ItemStack,ITEM_BOWL,ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM,ITEM_MUSHROOM_STEW,ITEM_FLOWER},crafting::{CraftingGrid,recipes}};
    let r=ItemRegistry::new();assert!(!r.all().iter().any(|d|d.name.contains("ensopado suspeito")));
    let mut g=CraftingGrid::new(2,2);
    for (i,id) in [ITEM_BOWL,ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM].into_iter().enumerate(){g.cells[i]=Some(ItemStack::new(&r,id,1));}
    let rs=recipes();assert_eq!(g.preview(&rs,&r).unwrap().item,ITEM_MUSHROOM_STEW);
    g.cells[3]=Some(ItemStack::new(&r,ITEM_FLOWER,1));assert!(g.preview(&rs,&r).is_none());
    println!("SUSPICIOUS_STEW_REGISTRY_OFF_OK ordinary_stew=1 new_recipe=0 new_item=0");
}
#[cfg(all(feature="experimental-suspicious-stew-core",not(feature="render")))]
mod core_tests {
use jogo_voxel::{suspicious_stew_core::{self as stew,Flower as F,Input as I,StewEffect as E},item::{ItemRegistry,ItemStack,ITEM_BOWL,ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM,ITEM_FLOWER,ITEM_STONE},crafting::CraftingGrid};

fn permutations(mut f:impl FnMut([usize;4])){
    for a in 0..4 {for b in 0..4 {for c in 0..4{for d in 0..4{
        let p=[a,b,c,d];let mut q=p;q.sort();if q==[0,1,2,3]{f(p);}
    }}}}
}
#[test]
fn every_flower_exact_effect_and_24_permutations(){
    let rows=[
        (F::Dandelion,E::Saturation,7),(F::Poppy,E::NightVision,100),(F::BlueOrchid,E::Saturation,7),
        (F::Allium,E::FireResistance,80),(F::AzureBluet,E::Blindness,160),(F::RedTulip,E::Weakness,180),
        (F::OrangeTulip,E::Weakness,180),(F::WhiteTulip,E::Weakness,180),(F::PinkTulip,E::Weakness,180),
        (F::OxeyeDaisy,E::Regeneration,160),(F::Cornflower,E::Leaping,120),(F::LilyOfTheValley,E::Poison,240),
        (F::WitherRose,E::Wither,160),(F::Torchflower,E::NightVision,100),
    ];
    assert_eq!(rows.map(|r|r.0),F::ALL);
    let mut total=0;
    for (flower,kind,ticks) in rows{
        let inputs=[I::Bowl,I::BrownMushroom,I::RedMushroom,I::Flower(flower)];
        permutations(|p|{
            let mut cells=[None;4];
            for i in 0..4{cells[p[i]]=Some(inputs[i]);}
            let plan=stew::plan_cells(&cells).unwrap();
            assert_eq!((plan.spec.kind,plan.spec.ticks),(kind,ticks));
            assert_eq!(plan.debit,p);total+=1;
        });
    }
    assert_eq!(total,336);
    println!("SUSPICIOUS_STEW_FLOWERS_OK flowers=14 effects=9 permutations=336");
}
#[test]
fn actual_grid_two_existing_flowers_and_refusals_nonmutating(){
    let r=ItemRegistry::new();
    let mut succeeded=0;
    for (item,flower) in [(ITEM_FLOWER,F::Poppy),(jogo_voxel::dye_palette::DANDELION_ITEM,F::Dandelion)]{
        for dim in [2,3]{
            let coords=if dim==2{[0,1,2,3]}else{[0,2,6,8]};
            let ids=[ITEM_BOWL,ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM,item];
            permutations(|p|{
                let mut g=CraftingGrid::new(dim,dim);
                for i in 0..4{g.cells[coords[p[i]]]=Some(ItemStack::new(&r,ids[i],2));}
                let before=g.clone();
                let plan=stew::plan_current_grid(&g,&r).unwrap();
                assert_eq!(plan.spec,flower.spec());assert_eq!(plan.debit,p.map(|i|coords[i]));assert_eq!(g,before);
                succeeded+=1;
            });
        }
    }
    let mut g=CraftingGrid::new(3,3);
    for (i,id) in [ITEM_BOWL,ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM,ITEM_FLOWER].into_iter().enumerate(){g.cells[i]=Some(ItemStack::new(&r,id,1));}
    let good=g.clone();
    for (slot,replacement) in [(2,Some(ITEM_BROWN_MUSHROOM)),(3,Some(ITEM_STONE)),(0,None),(4,Some(ITEM_FLOWER)),(4,Some(ITEM_BOWL))]{
        g=good.clone();g.cells[slot]=replacement.map(|i|ItemStack::new(&r,i,1));let before=g.clone();
        assert!(stew::plan_current_grid(&g,&r).is_none());assert_eq!(g,before);
    }
    g=good.clone();g.cells[0].as_mut().unwrap().count=0;assert!(stew::plan_current_grid(&g,&r).is_none());
    g=good.clone();g.width=2;assert!(stew::plan_current_grid(&g,&r).is_none());
    assert_eq!(succeeded,96);
    println!("SUSPICIOUS_STEW_GRID_OK existing_flowers=2 permutations=96 refusals=7 writes=0");
}

}
