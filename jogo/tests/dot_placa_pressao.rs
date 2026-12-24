use std::collections::{HashMap,HashSet};
use jogo_voxel::{
    block::{comparator_block,wire_block,wire_power,AIR,PRESSURE_PLATE,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON,
        SAND,SMOKER,STONE,STONE_PLATE_OFF,STONE_PLATE_ON,STONE_SLAB_BOTTOM,TNT},
    drops::DroppedItem,falling_blocks::FallingBlocks,
    item::{ItemRegistry,ItemStack,ITEM_COMPARATOR,ITEM_PRESSURE_PLATE},
    math::{Aabb,IVec3,Vec3},pressure_plate::{contacts,support_ok,StonePlates,RECHECK_TICKS},
    redstone::{power_at,Redstone},save::{game_from_bytes,game_to_bytes,save_version_of,
        world_to_bytes,PlayerSave},survival::SurvivalState,world::World,
};
fn p(x:i32,y:i32,z:i32)->IVec3 {IVec3::new(x,y,z)}
const PLATE:IVec3=IVec3::new(15,80,8);
const BELOW:IVec3=IVec3::new(15,79,8);
const WIRE:IVec3=IVec3::new(16,80,8);
const LAMP:IVec3=IVec3::new(17,80,8);
const LOWER_LAMP:IVec3=IVec3::new(15,79,9);
fn fixture()->World {
    let mut w=World::new(41);
    for x in 14..=17 { for z in 7..=9 {
        w.set_block_quiet(p(x,79,z),STONE);
    }}
    w.set_block_quiet(PLATE,STONE_PLATE_OFF);
    w.set_block_quiet(WIRE,wire_block(0));
    w.set_block_quiet(LAMP,REDSTONE_LAMP_OFF);
    w.set_block_quiet(LOWER_LAMP,REDSTONE_LAMP_OFF);
    w
}
fn entity(x:f32,y:f32,z:f32,r:f32)->Aabb {
    Aabb{min:Vec3::new(x-r,y,z-r),max:Vec3::new(x+r,y+1.,z+r)}
}
fn from_bodies(w:&World,bodies:impl IntoIterator<Item=Aabb>)->HashSet<IVec3>{
    let mut result=HashSet::new();
    for body in bodies { contacts(w,body,|p|{result.insert(p);}); }
    result
}
fn step(w:&mut World,r:&mut Redstone,runtime:&mut StonePlates,bodies:impl IntoIterator<Item=Aabb>){
    let set=from_bodies(w,bodies);
    runtime.step(w,r,set,|_|true,1);
    r.tick(w,0.05);
}
#[test]
fn duas_entidades_seguram_a_placa_e_saida_desliga_sem_duplo_pulso(){
    let mut w=fixture();let mut r=Redstone::new();let mut runtime=StonePlates::default();
    let a=entity(15.4,80.,8.5,0.3);let b=entity(15.7,80.,8.5,0.3);
    assert_eq!(from_bodies(&w,[a,b]),HashSet::from([PLATE]));
    step(&mut w,&mut r,&mut runtime,[a,b]);
    assert_eq!(w.get_block(PLATE),STONE_PLATE_ON);
    assert_eq!(wire_power(w.get_block(WIRE)),Some(15));
    assert_eq!((w.get_block(LAMP),w.get_block(LOWER_LAMP)),(REDSTONE_LAMP_ON,REDSTONE_LAMP_ON));
    for _ in 0..20 {step(&mut w,&mut r,&mut runtime,[b]);}
    assert_eq!(w.get_block(PLATE),STONE_PLATE_ON);
    for _ in 1..RECHECK_TICKS {step(&mut w,&mut r,&mut runtime,[]);}
    assert_eq!(w.get_block(PLATE),STONE_PLATE_ON);
    step(&mut w,&mut r,&mut runtime,[]);
    assert_eq!(w.get_block(PLATE),STONE_PLATE_OFF);
    assert_eq!(wire_power(w.get_block(WIRE)),Some(0));
    assert_eq!((w.get_block(LAMP),w.get_block(LOWER_LAMP)),(REDSTONE_LAMP_OFF,REDSTONE_LAMP_OFF));
}
#[test]
fn rechecagem_java_depende_da_fase_e_nao_reinicia_ao_ultimo_contato() {
    for leave_after in [1u64, RECHECK_TICKS] {
        let mut w=fixture();let mut r=Redstone::new();let mut runtime=StonePlates::default();
        let a=entity(15.5,80.,8.5,0.3);
        step(&mut w,&mut r,&mut runtime,[a]); // t=1 up, agenda t=21.
        for _ in 1..leave_after {step(&mut w,&mut r,&mut runtime,[a]);}
        let wait=1+RECHECK_TICKS-leave_after;
        for _ in 1..wait {
            step(&mut w,&mut r,&mut runtime,[]);
            assert_eq!(w.get_block(LAMP),REDSTONE_LAMP_ON);
        }
        step(&mut w,&mut r,&mut runtime,[]);
        assert_eq!(w.get_block(LAMP),REDSTONE_LAMP_OFF,"saida após t={leave_after}");
        assert_eq!(wait,if leave_after==1 {20}else{1});
    }
}
#[test]
fn altura_borda_placa_frio_e_drop_nao_disparam(){
    let mut w=fixture();let mut r=Redstone::new();let mut runtime=StonePlates::default();
    assert!(from_bodies(&w,[entity(15.5,81.,8.5,0.3)]).is_empty());
    assert!(from_bodies(&w,[entity(15.5,80.30,8.5,0.3)]).is_empty());
    assert!(from_bodies(&w,[entity(15.01,80.,8.02,0.025)]).is_empty());
    assert_eq!(from_bodies(&w,[entity(15.08,80.,8.08,0.01)]),HashSet::from([PLATE]));
    assert_eq!(from_bodies(&w,[entity(16.04,80.,8.5,0.3)]),HashSet::from([PLATE]));
    let reg=ItemRegistry::new();
    w.set_drop_records(&[DroppedItem::from_block(ItemStack::new(&reg,ITEM_PRESSURE_PLATE,1),PLATE)],&reg).unwrap();
    step(&mut w,&mut r,&mut runtime,[]);
    assert_eq!(w.get_block(PLATE),STONE_PLATE_OFF);
    runtime.step(&mut w,&mut r,HashSet::from([PLATE]),|_|false,1);
    assert_eq!(w.get_block(PLATE),STONE_PLATE_OFF);
    step(&mut w,&mut r,&mut runtime,[entity(15.5,80.,8.5,0.3)]);
    let changes=runtime.release_where(&mut w,&mut r,|p,_|p==PLATE);
    assert_eq!(changes,vec![PLATE]);
    r.tick(&mut w,0.);
    assert_eq!(w.get_block(LAMP),REDSTONE_LAMP_OFF);
}
#[test]
fn apoio_vazado_nao_aciona_e_remover_apoio_extingue_baixo_sem_energizar_templo(){
    let mut w=fixture();let mut r=Redstone::new();let mut runtime=StonePlates::default();
    let temple=p(11,80,8);
    w.set_block_quiet(temple,PRESSURE_PLATE);
    w.set_block_quiet(p(11,79,8),STONE);
    w.set_block_quiet(p(11,78,8),TNT); // nenhuma rotina nova mexe no gatilho/jogador existente.
    assert!(!jogo_voxel::redstone::is_source_on(PRESSURE_PLATE));
    assert!(from_bodies(&w,[entity(11.5,80.,8.5,0.3)]).is_empty());
    w.set_block_quiet(BELOW,STONE_SLAB_BOTTOM);
    assert!(!support_ok(&w,PLATE));
    step(&mut w,&mut r,&mut runtime,[entity(15.5,80.,8.5,0.3)]);
    assert_eq!(w.get_block(PLATE),STONE_PLATE_OFF);
    w.set_block_quiet(BELOW,jogo_voxel::block::OAK_FENCE);
    assert!(support_ok(&w,PLATE),"apoio central na ponta do poste");
    w.set_block_quiet(BELOW,STONE);
    step(&mut w,&mut r,&mut runtime,[entity(15.5,80.,8.5,0.3)]);
    w.set_block_quiet(BELOW,AIR);
    w.set_block_quiet(PLATE,AIR); // pop_unsupported, já existente, entrega um item no App.
    step(&mut w,&mut r,&mut runtime,[]);
    assert_eq!(w.get_block(LAMP),REDSTONE_LAMP_OFF);
    assert_eq!(w.get_block(LOWER_LAMP),REDSTONE_LAMP_OFF);
    assert_eq!(w.get_block(temple),PRESSURE_PLATE);
    assert_eq!(w.get_block(p(11,78,8)),TNT);
    assert_eq!(power_at(&w,temple+IVec3::new(1,0,0)),0);
}
#[test]
fn save_canoniza_ligada_reconcilia_lampada_e_preserva_hierarquia_anterior(){
    let mut w=fixture();let mut r=Redstone::new();let mut runtime=StonePlates::default();
    w.set_block_quiet(p(8,80,8),SMOKER);
    w.set_block_quiet(p(9,80,8),comparator_block(0,false,0));
    let sand=p(7,97,8);
    w.set_block_quiet(sand,SAND);
    let mut falling=FallingBlocks::new();
    falling.notify_edit(&w,sand);for _ in 0..8 { let _=falling.tick(&mut w); }
    let rows=falling.saved_records(&w).unwrap();
    assert!(w.set_falling_records(&rows));
    let feet=Vec3::new(8.5,82.,8.5);
    let mut player=PlayerSave::new(feet,0.,0.,feet,SurvivalState::new());
    player.survival.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_COMPARATOR,3));
    step(&mut w,&mut r,&mut runtime,[entity(15.5,80.,8.5,0.3)]);
    assert_eq!(w.get_block(LAMP),REDSTONE_LAMP_ON);
    let bytes=game_to_bytes(&w,Some(&player),&HashMap::new());
    assert_eq!(save_version_of(&bytes),Some(28));
    let mut back=game_from_bytes(&bytes).unwrap();
    assert_eq!(back.world.get_block(PLATE),STONE_PLATE_OFF);
    assert_eq!(back.world.falling_records(),rows);
    let mut r=Redstone::new();
    r.revalidate_loaded_powered_rails(&back.world);
    r.tick(&mut back.world,0.);
    assert_eq!(back.world.get_block(LAMP),REDSTONE_LAMP_OFF);
    assert_eq!(back.world.get_block(LOWER_LAMP),REDSTONE_LAMP_OFF);
    let back=back;
    assert_eq!(back.player.as_ref().unwrap().survival.inventory.slots[0],player.survival.inventory.slots[0]);
    let mut w=back.world;
    w.set_block_quiet(PLATE,AIR);
    assert_eq!(save_version_of(&game_to_bytes(&w,Some(&player),&HashMap::new())),Some(27));
    w.set_block_quiet(p(8,80,8),AIR);
    assert_eq!(save_version_of(&game_to_bytes(&w,Some(&player),&HashMap::new())),Some(26));
    player.survival.inventory.slots[0]=None;
    assert_eq!(save_version_of(&game_to_bytes(&w,Some(&player),&HashMap::new())),Some(25));
    w.set_block_quiet(p(9,80,8),AIR);
    assert_eq!(save_version_of(&world_to_bytes(&w)),Some(24));
}

#[test]
fn ciclo_real_de_mobs_vivos_exclui_projecao_ecologica_e_morto() {
    use jogo_voxel::mobs::{Mob,MobKind,update_mobs_weather_with_plate_probe};
    let w=fixture();
    let feet=Vec3::new(15.5,80.,8.5);
    let mut dead=Mob::new(MobKind::Cow,feet,1);dead.health=0.;
    let mut eco=Mob::new(MobKind::Cow,feet,2);eco.eco_id=Some(11);
    let animal=Mob::new(MobKind::Cow,feet,3);
    let mut mobs=vec![dead,eco,animal];
    let mut visited=Vec::new();
    update_mobs_weather_with_plate_probe(&mut mobs,&w,feet,false,1.,0.05,false,None,|m|{
        assert!(m.health>0. && m.eco_id.is_none());
        contacts(&w,m.aabb(),|p|visited.push((m.id,p)));
    });
    assert_eq!(visited.len(),1);
    assert_eq!(visited[0].1,PLATE);
}
