use std::collections::HashMap;
use jogo_voxel::{
    block::{AIR,COMPOSTER,STONE},hud::{trade_hit_test,trade_layout,TradeHit},
    item::{Inventory,ItemRegistry,ItemStack,ITEM_EMERALD,ITEM_WHEAT},math::{IVec3,Vec3},
    mobs::{update_mobs,Mob,MobKind},
    save::{game_from_bytes,game_to_bytes_extras,SaveExtras,VillageSave},
    village::{execute_trade,Profession,TradeError,VillageState,VillagerData,RESTOCK_SECS},
    world::World,
};
const POS:Vec3=Vec3::new(8.5,81.,8.5);
const VIEW:Vec3=Vec3::new(8.5,81.,5.5);
// Estação ocupa uma parede da célula: alcance real sem atravessar
// pedra. Os dois blocos acima mantêm o recinto mesmo se a estação sair.
const STATION:IVec3=IVec3::new(9,81,8);
const HOME:IVec3=IVec3::new(8,81,8);

fn fixture()->(World,Vec<Mob>,Inventory) {
    let r=ItemRegistry::new();
    let mut w=World::new(41);
    for x in 6..=12 {for z in 5..=11 {w.set_block_quiet(IVec3::new(x,80,z),STONE);}}
    // Um recinto impede que o passeio normal saia da região do trabalho.
    for x in 7..=9 {for z in 7..=9 {
        if x!=8 || z!=8 {
            for y in 81..=83 {w.set_block_quiet(IVec3::new(x,y,z),STONE);}
        }
    }}
    w.set_block(STATION,COMPOSTER);
    let mut m=Mob::new(MobKind::Villager,POS,17);
    m.state=jogo_voxel::mobs::MobState::Work;m.think_timer=1000.;
    let mut data=VillagerData::new(Some(Profession::Farmer),HOME,HOME,STATION,HOME);
    let mut inventory=Inventory::new();
    for slot in &mut inventory.slots[0..6] {
        *slot=Some(ItemStack::new(&r,ITEM_WHEAT,64));
    }
    let row=trade_layout(16./9.).rows[0];
    let Some(TradeHit::Offer(index))=trade_hit_test(&trade_layout(16./9.),((row.0+row.2)/2.,(row.1+row.3)/2.)) else {panic!("linha de comércio")};
    for _ in 0..16 {
        assert_eq!(execute_trade(&mut data,index,&mut inventory,&r).unwrap().result_count,1);
    }
    assert_eq!(inventory.count_plain_item(ITEM_WHEAT),29);
    assert_eq!(inventory.count_plain_item(ITEM_EMERALD),16);
    assert_eq!(data.restock_timer,RESTOCK_SECS);
    assert_eq!(data.level,3);
    assert_eq!(data.xp,32);
    assert_eq!(execute_trade(&mut data,index,&mut inventory,&r),Err(TradeError::SoldOut));
    m.villager=Some(data);
    (w,vec![m],inventory)
}

fn step(w:&World,mobs:&mut Vec<Mob>,seconds:f32,sun:f32) {
    for _ in 0..(seconds*20.) as usize {
        update_mobs(mobs,w,VIEW,true,sun,0.05);
    }
    assert_eq!(mobs.len(),1);
    assert!((mobs[0].pos-POS).length()<2.);
}
fn reload(w:&World,mobs:&[Mob])->(World,Vec<Mob>) {
    let st=VillageState::default();
    let data=game_to_bytes_extras(w,None,&SaveExtras {
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,
        village:Some(VillageSave{state:&st,mobs}),endgame:None,structures:None,
        brewing:None,wither:None,beacons:None,
    });
    let save=game_from_bytes(&data).unwrap();
    (save.world,save.village_mobs)
}

#[test]
fn estoque_nao_reaparece_apos_reabrir_se_quebrou_o_bloco_de_trabalho() {
    let (mut w,mobs,_)=fixture();
    w.set_block(STATION,AIR);
    let (w,mut mobs)=reload(&w,&mobs);
    assert_eq!(mobs[0].villager.unwrap().uses[0],16);
    step(&w,&mut mobs,RESTOCK_SECS+1.,0.75);
    let data=mobs[0].villager.unwrap();
    assert_eq!(data.uses[0],16,"sem estação, oferta deve continuar esgotada");
    assert_eq!((data.xp,data.level,data.workstation),(32,3,STATION));
}

#[test]
fn pedra_nao_substitui_estacao_e_repor_no_mesmo_endereco_mantem_o_vinculo() {
    let r=ItemRegistry::new();
    let (mut w,mut mobs,mut inv)=fixture();
    w.set_block(STATION,STONE);
    step(&w,&mut mobs,RESTOCK_SECS+1.,0.75);
    let data=mobs[0].villager.as_mut().unwrap();
    let before=inv.clone();
    assert_eq!(execute_trade(data,0,&mut inv,&r),Err(TradeError::SoldOut));
    assert_eq!(inv.slots,before.slots);
    assert_eq!(data.restock_timer,0.);
    assert_eq!((data.uses[0],data.xp,data.level,data.workstation),(16,32,3,STATION));

    w.set_block(STATION,COMPOSTER);
    step(&w,&mut mobs,0.10,0.);
    assert_eq!(mobs[0].villager.unwrap().uses[0],16);
    step(&w,&mut mobs,0.10,0.75);
    let (w,mut mobs)=reload(&w,&mobs);
    assert_eq!(w.get_block(STATION),COMPOSTER);
    let data=mobs[0].villager.as_mut().unwrap();
    assert_eq!((data.uses[0],data.xp,data.level,data.workstation),(0,32,3,STATION));
    assert_eq!(data.profession,Some(Profession::Farmer));
    let paid=execute_trade(data,0,&mut inv,&r).unwrap();
    assert_eq!((paid.cost_count,paid.result_count),(20,1));
    assert_eq!(inv.count_plain_item(ITEM_WHEAT),9);
    assert_eq!(inv.count_plain_item(ITEM_EMERALD),17);
    assert_eq!((data.uses[0],data.xp,data.level),(1,34,3));
}

#[test]
fn posto_real_proximo_reabastece_no_prazo_anterior() {
    let (w,mut mobs,_)=fixture();
    step(&w,&mut mobs,159.,0.75);
    assert_eq!(mobs[0].villager.unwrap().uses[0],16);
    step(&w,&mut mobs,2.,0.75);
    let data=mobs[0].villager.unwrap();
    assert_eq!((data.uses[0],data.xp,data.level,data.workstation),(0,32,3,STATION));
}
