use std::collections::HashMap;
use jogo_voxel::{
    block::{comparator_block,comparator_state,wire_block,wire_power,AIR,FURNACE,STONE,
        REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON},
    chunk::ChunkPos,crafting::{recipes,CraftingGrid},furnace::FurnaceState,
    item::{ItemRegistry,ItemStack,ITEM_COAL,ITEM_COMPARATOR,ITEM_IRON_INGOT,ITEM_QUARTZ,
        ITEM_RAW_IRON,ITEM_REDSTONE_TORCH,ITEM_STONE},
    math::IVec3,redstone::{comparator_evaluate,power_at,Redstone},
    save::{game_from_bytes,game_to_bytes},
    world::World,
};
fn p(x:i32,z:i32)->IVec3{IVec3::new(x,81,z)}
type Furnaces=HashMap<IVec3,FurnaceState>;
fn fixture()->World{
    let mut w=World::new(10);
    for x in 12..21 {for z in 5..12 {w.set_block_quiet(p(x,z)+IVec3::new(0,-1,0),STONE);}}
    w.set_block_quiet(p(15,8),FURNACE);
    w.set_block_quiet(p(16,8),comparator_block(2,false,0));
    w.set_block_quiet(p(17,8),wire_block(0));
    w.set_block_quiet(p(18,8),REDSTONE_LAMP_OFF);
    w
}
fn settle(w:&mut World,r:&mut Redstone,stock:&Furnaces,reg:&ItemRegistry){
    for _ in 0..40 {
        r.tick_for_furnaces(w,0.05,stock,reg);
        if r.pending()==0{return;}
    }
    panic!("comparador não convergiu");
}
fn signal(w:&World)->u8 {comparator_state(w.get_block(p(16,8))).unwrap().output}
#[test]
fn caixa_real_de_tres_slots_vazia_parcial_cheia_e_retirada(){
    let (mut w,mut r,reg)=(fixture(),Redstone::new(),ItemRegistry::new());
    let hot=p(15,8);
    let mut stock=Furnaces::from([(hot,FurnaceState::new())]);
    r.notify_furnace_inventory(&w,hot);
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(signal(&w),0);
    stock.get_mut(&hot).unwrap().input=Some(ItemStack::new(&reg,ITEM_RAW_IRON,64));
    r.notify_furnace_inventory(&w,hot);
    r.tick_for_furnaces(&mut w,0.,&stock,&reg);
    assert_eq!(signal(&w),0);
    r.tick_for_furnaces(&mut w,0.05,&stock,&reg);
    assert_eq!(signal(&w),0);
    r.tick_for_furnaces(&mut w,0.05,&stock,&reg);
    assert_eq!(signal(&w),5);
    assert_eq!(wire_power(w.get_block(p(17,8))),Some(5));
    assert_eq!(w.get_block(p(18,8)),REDSTONE_LAMP_ON);
    assert_eq!(power_at(&w,p(16,9)),0);
    let f=stock.get_mut(&hot).unwrap();
    f.fuel=Some(ItemStack::new(&reg,ITEM_COAL,64));
    f.output=Some(ItemStack::new(&reg,ITEM_IRON_INGOT,64));
    r.notify_furnace_inventory(&w,hot);
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(signal(&w),15);
    assert_eq!(wire_power(w.get_block(p(17,8))),Some(15));
    *stock.get_mut(&hot).unwrap()=FurnaceState::new();
    r.notify_furnace_inventory(&w,hot);
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(signal(&w),0);
    assert_eq!(wire_power(w.get_block(p(17,8))),Some(0));
    assert_eq!(w.get_block(p(18,8)),REDSTONE_LAMP_OFF);
    for _ in 0..20 {assert!(r.tick_for_furnaces(&mut w,0.05,&stock,&reg).is_empty());}
    assert_eq!(r.pending(),0);
}
#[test]
fn save_reabertura_vizinho_descarregado_e_reinserido_revalidam(){
    let (mut w,mut r,reg)=(fixture(),Redstone::new(),ItemRegistry::new());
    let hot=p(15,8);
    let mut stock=Furnaces::new();
    let mut f=FurnaceState::new();f.input=Some(ItemStack::new(&reg,ITEM_RAW_IRON,64));
    stock.insert(hot,f);
    r.notify_furnace_inventory(&w,hot);
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(signal(&w),5);
    let back=game_from_bytes(&game_to_bytes(&w,None,&stock)).unwrap();
    let mut w=back.world;let stock=back.furnaces;
    let mut r=Redstone::new();
    r.revalidate_loaded_powered_rails(&w);
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(signal(&w),5);
    let cp=ChunkPos::new(0,0);
    let unloaded=w.remove_chunk(cp).unwrap();
    assert_eq!(w.get_block(hot),AIR);
    r.revalidate_powered_rails(&w,cp);
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(signal(&w),0);
    assert_eq!(w.get_block(p(18,8)),REDSTONE_LAMP_OFF);
    assert!(w.chunk(cp).is_none());
    w.insert_chunk(unloaded);
    r.revalidate_powered_rails(&w,cp);
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(signal(&w),5);
    assert_eq!(w.get_block(p(18,8)),REDSTONE_LAMP_ON);
}
#[test]
fn saida_analogica_atravessa_um_solido_sem_subir_para_15(){
    let (mut w,mut r,reg)=(fixture(),Redstone::new(),ItemRegistry::new());
    let hot=p(15,8);
    w.set_block_quiet(p(17,8),STONE);
    w.set_block_quiet(p(18,8),wire_block(0));
    let mut f=FurnaceState::new();f.input=Some(ItemStack::new(&reg,ITEM_RAW_IRON,64));
    let stock=Furnaces::from([(hot,f)]);
    r.notify_furnace_inventory(&w,hot);
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(signal(&w),5);
    assert_eq!(wire_power(w.get_block(p(18,8))),Some(5));
}
#[test]
fn compara_iguais_subtrai_e_lado_direcionado_em_circuito(){
    let (mut w,mut r,reg)=(fixture(),Redstone::new(),ItemRegistry::new());
    let hot=p(15,8);
    let side=p(16,6);
    w.set_block_quiet(side,FURNACE);
    w.set_block_quiet(p(16,7),comparator_block(1,false,0));
    let mut f=FurnaceState::new();f.input=Some(ItemStack::new(&reg,ITEM_RAW_IRON,64));
    let mut stock=Furnaces::from([(hot,f),(side,f)]);
    for h in [hot,side]{r.notify_furnace_inventory(&w,h);}
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(signal(&w),5);
    assert!(r.cycle_comparator(&mut w,p(16,8),&stock,&std::collections::HashMap::new(),&reg));
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(signal(&w),0);
    stock.get_mut(&side).unwrap().input=Some(ItemStack::new(&reg,ITEM_RAW_IRON,28));
    r.notify_furnace_inventory(&w,side);
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(comparator_state(w.get_block(p(16,7))).unwrap().output,3);
    assert_eq!(signal(&w),2);
    assert_eq!(wire_power(w.get_block(p(17,8))),Some(2));
    assert_eq!(comparator_evaluate(8,4,7,true),1);
    assert_eq!(comparator_evaluate(8,4,9,false),0);
}
#[test]
fn receita_ids_e_estoque_de_fornalha_nao_usa_tempo(){
    let reg=ItemRegistry::new();
    let mut grid=CraftingGrid::new(3,3);
    for (i,item) in [(1,ITEM_REDSTONE_TORCH),(3,ITEM_REDSTONE_TORCH),(4,ITEM_QUARTZ),
        (5,ITEM_REDSTONE_TORCH),(6,ITEM_STONE),(7,ITEM_STONE),(8,ITEM_STONE)] {
        grid.cells[i]=Some(ItemStack::new(&reg,item,1));
    }
    assert_eq!(grid.craft_once(&recipes(),&reg).unwrap().item,ITEM_COMPARATOR);
    let mut f=FurnaceState::new();f.burn_remaining=100.;f.cook_progress=2.;f.xp_pending=17.;
    assert_eq!(f.analog_signal(&reg),0);
    for facing in 0..4 {
        for subtract in [false,true] {
            for output in 0..16 {
                let id=comparator_block(facing,subtract,output);
                let parsed=comparator_state(id).unwrap();
                assert_eq!((parsed.facing,parsed.subtract,parsed.output),(facing,subtract,output));
                assert_eq!(fixture().registry.get(id).name,"comparador de redstone");
            }
        }
    }
}

#[test]
fn fornalha_acesa_troca_balde_de_lava_e_emite_so_mutacao_de_slots(){
    use jogo_voxel::item::{ITEM_BUCKET,ITEM_LAVA_BUCKET};
    let (mut w,mut r,reg)=(fixture(),Redstone::new(),ItemRegistry::new());
    let hot=p(15,8);
    let f=FurnaceState{
        input:Some(ItemStack::new(&reg,ITEM_RAW_IRON,64)),
        fuel:Some(ItemStack::new(&reg,ITEM_LAVA_BUCKET,1)),
        ..FurnaceState::new()
    };
    let mut stock=Furnaces::from([(hot,f)]);
    r.notify_furnace_inventory(&w,hot);
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(signal(&w),10);
    let furnace=stock.get_mut(&hot).unwrap();
    let before=furnace.inventory_slots();
    furnace.tick(0.125,&reg);
    assert_ne!(before,furnace.inventory_slots());
    assert_eq!(furnace.fuel.unwrap().item,ITEM_BUCKET);
    r.notify_furnace_inventory(&w,hot);
    settle(&mut w,&mut r,&stock,&reg);
    assert_eq!(signal(&w),5);
    let furnace=stock.get_mut(&hot).unwrap();
    let before=furnace.inventory_slots();
    furnace.tick(0.125,&reg);
    assert_eq!(before,furnace.inventory_slots());
    assert_eq!(r.pending(),0);
}
