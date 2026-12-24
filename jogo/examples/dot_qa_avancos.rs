//! Um único mundo descartável para coleta, comida, portal, animais e
//! recipientes, com catálogo da instalação Java em runtime.
//! Não incorpora dados locais.
use jogo_voxel::{
    advancement_qa, alchemy::BrewingStandState,
    block::{gate_block,AIR,CHEST,BREWING_STAND,GRASS,OAK_FENCE,STONE,STONE_BRICKS,TORCH,WATER},
    chunk::{ChunkPos,WORLD_HEIGHT}, cod::{self,CodFleet,CodRecord},
    dimension::create_portal, drops::DroppedItem, dye_palette::DyeColor,
    farm_save::{self,FarmRecord}, item::{ItemRegistry,ItemStack,ITEM_CRAFTING_TABLE,
        ITEM_BREAD,ITEM_PLANKS,ITEM_WHEAT,ITEM_BONE,ITEM_WATER_BUCKET,ITEM_WATER_BOTTLE},
    math::{IVec3,Vec3}, mobs::{MobKind,mob_def,nearest_mob_hit}, physics::Player, raycast::raycast,
    save::{save_game_extras,PlayerSave,SaveExtras}, shell::{create_world_entry,list_worlds},
    storage::ChestState, survival::{GameMode,SurvivalState}, wolf::{self,WolfRecord}, world::World,
};
use std::collections::{HashMap,HashSet};
const COW_ID:u64=(1<<63)|601;
const WOLF_ID:u64=(1<<63)|605;
const COD_ID:u32=1;
#[derive(Clone,Copy)]
struct Layout{base:IVec3}
impl Layout{
    fn at(self,x:i32,y:i32,z:i32)->IVec3{self.base+IVec3::new(x,y,z)}
    fn feet(self,x:f32,z:f32)->Vec3{Vec3::new(self.base.x as f32+x,self.base.y as f32,self.base.z as f32+z)}
    fn chest(self)->IVec3{self.at(-2,0,3)}
    fn stand(self)->IVec3{self.at(3,0,3)}
    fn cow_gate(self)->IVec3{self.at(-2,0,6)}
    fn wolf_gate(self)->IVec3{self.at(4,0,6)}
    fn cod(self)->Vec3{self.feet(10.8,10.5)+Vec3::new(0.,-0.8,0.)}
}
fn add_arena(w:&mut World,a:Layout,items:&ItemRegistry)->(HashMap<IVec3,ChestState>,HashMap<IVec3,BrewingStandState>){
    assert!(a.base.y>=4&&a.base.y+5<WORLD_HEIGHT);
    let mut chunks=HashSet::new();
    // The original portal and its apron end at z+1. Extend only behind
    // the player, preserving the old spawn and portal blocks exactly.
    for z in 2..=15 { for x in -6..=14 {
        let p=a.at(x,0,z);
        chunks.insert(ChunkPos::from_world(p.x,p.z));
        let pool=(9..=12).contains(&x)&&(8..=12).contains(&z);
        let pen=(((-5..=0).contains(&x))||((2..=7).contains(&x)))&&(6..=13).contains(&z);
        for y in -3..=4{
            let block=if y==-3{STONE}
                else if y==-2{if pool&&x>9{WATER}else{STONE}}
                else if y==-1{if pool{WATER}else if pen{GRASS}else{STONE_BRICKS}}
                else if y==0{
                    if x==-6||x==14||z==15||(z==2&&!(-2..=3).contains(&x)){OAK_FENCE}
                    else if p==a.cow_gate()||p==a.wolf_gate(){gate_block(false,0)}
                    else if pen&&(z==6||z==13||[-5,0,2,7].contains(&x)){OAK_FENCE}
                    else{AIR}
                }else{AIR};
            w.set_block_quiet(a.at(x,y,z),block);
        }
    }}
    // North walkway from z+2 connects both pens, chest and stand. The
    // east pool is recessed two blocks with a one-block shallow ledge
    // along its west edge. Its floor and four banks are solid.
    w.set_block_quiet(a.chest(),CHEST);
    w.set_block_quiet(a.stand(),BREWING_STAND);
    for (x,z) in [(-5,3),(13,3),(-5,14),(13,14),(1,8),(8,6),(8,14),(1,14)]{
        w.set_block_quiet(a.at(x,0,z),TORCH);
    }
    let mut positions=chunks.into_iter().collect::<Vec<_>>();positions.sort_by_key(|p|(p.x,p.z));
    w.relight_positions(&positions);
    let cows=[-3.1,-1.7].map(|x|FarmRecord{id:COW_ID+u64::from(x>-2.)*2,kind:MobKind::Cow,
        pos:a.feet(x+0.5,9.5),yaw:0.,health:mob_def(MobKind::Cow).max_health,
        juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:DyeColor::White,egg_seconds_left:None, extra:None,});
    w.set_farm_records(&cows).unwrap();
    assert!(w.set_wolf_records(&[WolfRecord{id:WOLF_ID,rng:9,pos:a.feet(4.5,9.5),yaw:0.,
        health:wolf::WILD_HEALTH,anger:0.,tamed:false,sitting:false,collar:jogo_voxel::dye_palette::DyeColor::Red,variant:jogo_voxel::wolf_variant::WolfVariant::Pale,armor:None}]));
    assert!(w.set_cod_records(&[CodRecord{species:cod::FishSpecies::Cod,puff:jogo_voxel::pufferfish::PuffState::Small,tropical:None,id:COD_ID,pos:a.cod(),yaw:0.,health:3,name:None}]));
    let mut chest=ChestState::new();
    for (i,(kind,count)) in [(ITEM_WHEAT,8),(ITEM_BONE,12),(ITEM_WATER_BUCKET,1)].into_iter().enumerate(){
        chest.slots[i]=Some(ItemStack::new(items,kind,count));
    }
    let mut stand=BrewingStandState::new();
    stand.bottles[0]=Some(ItemStack::new(items,ITEM_WATER_BOTTLE,1));
    (HashMap::from([(a.chest(),chest)]),HashMap::from([(a.stand(),stand)]))
}
fn aim(camera:&mut Player,point:Vec3){
    let d=point-camera.eye();
    camera.yaw=(-d.x).atan2(-d.z);camera.pitch=d.y.atan2(d.x.hypot(d.z));
}
fn walk(camera:&mut Player,world:&World,target:Vec3){
    for _ in 0..260{
        let delta=Vec3::new(target.x-camera.pos.x,0.,target.z-camera.pos.z);
        if delta.length()<0.18{break;}
        camera.update(world,delta.normalized(),false,false,0.05);
    }
    assert!((camera.pos-target).length()<0.35,"route blocked {:?} -> {:?}",camera.pos,target);
}
fn prove_arena(w:&mut World,a:Layout,spawn:Vec3){
    let mut camera=Player::new(spawn);
    walk(&mut camera,w,a.feet(0.5,4.5));
    aim(&mut camera,a.feet(-1.5,3.5)+Vec3::new(0.,0.5,0.));
    assert_eq!(raycast(w,camera.eye(),camera.look_dir(),4.).unwrap().block,a.chest());
    walk(&mut camera,w,a.feet(1.5,4.5));
    aim(&mut camera,a.feet(3.5,3.5)+Vec3::new(0.,0.4,0.));
    assert_eq!(raycast(w,camera.eye(),camera.look_dir(),4.).unwrap().block,a.stand());
    let mut mobs=Vec::new();farm_save::restore(&mut mobs,&w.farm_records(),0);
    assert!(wolf::restore(&mut mobs,w.wolf_records()));
    assert_eq!(mobs.len(),3);
    for (gate,gx,kind) in [(a.cow_gate(),-1.5,MobKind::Cow),(a.wolf_gate(),4.5,MobKind::Wolf)]{
        walk(&mut camera,w,a.feet(gx,4.5));
        assert_eq!(jogo_voxel::block::gate_info(w.get_block(gate)),Some((false,0)));
        aim(&mut camera,a.feet(gx,6.5)+Vec3::new(0.,0.8,0.));
        assert_eq!(raycast(w,camera.eye(),camera.look_dir(),4.).unwrap().block,gate);
        w.set_block_quiet(gate,gate_block(true,0));
        walk(&mut camera,w,a.feet(gx,7.4));
        for m in mobs.iter().filter(|m|m.kind==kind){
            aim(&mut camera,m.pos+Vec3::new(0.,m.def().height/2.,0.));
            let (i,d)=nearest_mob_hit(&mobs,camera.eye(),camera.look_dir(),4.).expect("mira animal");
            assert_eq!(mobs[i].id,m.id);
            assert!(raycast(w,camera.eye(),camera.look_dir(),6.).is_none_or(|h|h.distance>=d));
        }
        walk(&mut camera,w,a.feet(gx,4.5));
        w.set_block_quiet(gate,gate_block(false,0));
    }
    walk(&mut camera,w,a.feet(8.5,4.5));
    walk(&mut camera,w,a.feet(8.5,10.5));
    let mut fleet=CodFleet::default();assert!(fleet.restore(w.cod_records()));
    assert!(cod::submerged(w,a.cod()));
    aim(&mut camera,a.cod()+Vec3::new(0.,0.12,0.));
    assert_eq!(fleet.target(w,camera.eye(),camera.look_dir(),4.5),Some(COD_ID));
    for z in 8..=12{assert_eq!(w.get_block(a.at(9,-2,z)),STONE);assert_eq!(w.get_block(a.at(12,-2,z)),WATER);}
    for x in 9..=12{assert_eq!(w.get_block(a.at(x,-3,10)),STONE);}
    walk(&mut camera,w,a.feet(8.5,4.5));walk(&mut camera,w,a.feet(0.5,4.5));walk(&mut camera,w,spawn);
}

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let root=std::path::PathBuf::from(args.next().ok_or("use dot_qa_avancos <pasta-nova>")?);
    if args.next().is_some(){return Err("pasta nova única".into());}
    std::fs::create_dir(&root)?;
    let seed=693;let mut w=World::new(seed);
    let portal=create_portal(&mut w,Vec3::new(8.5,160.,8.5));
    let pos=Vec3::new(portal.min.x as f32+0.5,portal.min.y as f32,portal.min.z as f32+1.5);
    // Os itens começam no chão, não no histórico de critérios. O
    // jogador coleta de verdade, come e atravessa o portal para revelar
    // as abas do catálogo original que corresponderem a esses eventos.
    let items=ItemRegistry::new();
    let layout=Layout{base:portal.min};
    let apron=(-2..=3).flat_map(|x|(-1..=1).flat_map(move|z|(-1..=4).map(move|y|layout.at(x,y,z))))
        .map(|p|(p,w.get_block(p))).collect::<Vec<_>>();
    let (chests,brewing)=add_arena(&mut w,layout,&items);
    assert!(apron.iter().all(|&(p,id)|w.get_block(p)==id));
    let drops=[
        DroppedItem::new(ItemStack::new(&items,ITEM_CRAFTING_TABLE,1),pos+Vec3::new(0.,0.2,0.),Vec3::ZERO),
        DroppedItem::new(ItemStack::new(&items,ITEM_BREAD,2),pos+Vec3::new(0.25,0.2,0.15),Vec3::ZERO),
        DroppedItem::new(ItemStack::new(&items,ITEM_PLANKS,6),pos+Vec3::new(-0.25,0.2,0.15),Vec3::ZERO),
    ];
    w.set_drop_records(&drops,&items).map_err(|e|format!("itens: {e:?}"))?;
    let mut survival=SurvivalState::new();survival.hunger=12.;survival.saturation=2.;
    let p=PlayerSave::new(pos,0.,0.,pos,survival);
    let entry=create_world_entry(&root.join("mundos"),"QA avanços",seed,GameMode::Survival.name())?;
    save_game_extras(&w,&p,&SaveExtras{furnaces:&HashMap::new(),chests:&chests,
        button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),
        tech:None,village:None,endgame:None,structures:None,brewing:Some(&brewing),wither:None,beacons:None},&entry.save_path)?;
    advancement_qa::sign_new(&root,&entry.save_path)?;
    assert!(advancement_qa::is_qa_save(&root,&entry.save_path));
    let original=std::fs::read(&entry.save_path)?;
    let (session,mut game)=advancement_qa::Session::open(&root,&entry.save_path)?;
    assert!(session.progress.obtained.is_empty());
    let player=game.player.ok_or("jogador ausente")?;
    assert_eq!(player.survival.hunger,12.);
    assert!(player.survival.inventory.slots.iter().all(Option::is_none));
    assert_eq!(player.pos,pos);assert_eq!(player.spawn,pos);
    assert_eq!(game.chests,chests);assert_eq!(game.brewing[&layout.stand()].bottles,brewing[&layout.stand()].bottles);
    assert!(apron.iter().all(|&(p,id)|game.world.get_block(p)==id));
    assert_eq!(game.world.drop_records().len(),3);
    assert_eq!(game.world.drop_records().iter().map(|d|d.stack.count as usize).sum::<usize>(),9);
    assert_eq!(list_worlds(&root.join("mundos")).len(),1);
    prove_arena(&mut game.world,layout,pos);
    assert_eq!(std::fs::read(&entry.save_path)?,original);
    println!("ADVANCEMENT_ARENA_PREPARE_OK worlds=1 cows=2 wolf=1 cod=1 chest=3 potion=1 walk=1 portal_unchanged=1 reopened=1 source_unchanged=1");
    println!("ADVANCEMENT_QA_PREPARE_OK portal=1 signed=1 empty=1");
    println!("ADVANCEMENT_SCREEN_SCENE_OK drops=3 units=9 table=1 bread=2 hunger=12 progress=0");
    Ok(())
}
