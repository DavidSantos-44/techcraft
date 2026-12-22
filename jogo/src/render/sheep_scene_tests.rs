//! Prova da cena preparada de ovelhas, sem a feature experimental de culling.
use super::*;
use crate::item::ITEM_WHEAT;

#[test]
#[ignore = "precisa da cópia descartável preparada de QA ovelhas e cores"]
fn geral_ovelhas_cores_preparadas_app() {
    use crate::{dye_palette::DyeColor as C,item::ITEM_SHEARS};
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_SHEEP_ROOT").unwrap());
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter()
        .find(|e|e.slug=="qa-ovelhas-e-cores").unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.eco=None;
    app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    let white_id=(1u64<<63)|101;let red_id=white_id+2;let yellow_id=white_id+4;
    let index=|app:&App,id|app.mobs.iter().position(|m|m.id==id).unwrap();
    assert_eq!(app.mobs.iter().filter(|m|m.farm_kept).count(),3);
    assert_eq!(app.mobs[index(&app,white_id)].wool_color(),C::White);
    assert_eq!(app.mobs[index(&app,red_id)].wool_color(),C::Red);
    assert_eq!(app.mobs[index(&app,yellow_id)].wool_color(),C::Yellow);
    assert_eq!(app.held_stack().unwrap().item,C::Blue.dye());
    assert_eq!(app.held_stack().unwrap().count,4);
    // A câmera de entrada real já mira a branca.
    app.use_right(true);app.use_right(true);
    assert_eq!(app.mobs[index(&app,white_id)].wool_color(),C::Blue);
    assert_eq!(app.held_stack().unwrap().count,3);
    app.survival.inventory.selected=1;
    assert_eq!(app.held_stack().unwrap().item,ITEM_SHEARS);
    let durability=app.held_stack().unwrap().durability.unwrap();
    app.use_right(true);app.use_right(true);
    assert!(app.mobs[index(&app,white_id)].is_sheared());
    assert_eq!(app.held_stack().unwrap().durability,Some(durability-1));
    assert_eq!(app.drops.len(),1);
    let wool=app.drops[0].stack;
    assert_eq!(wool.item,C::Blue.wool());assert!((1..=3).contains(&wool.count));
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
    assert!(app.save_game());app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;
    assert_eq!(app.mobs[index(&app,white_id)].wool_color(),C::Blue);
    assert!(app.mobs[index(&app,white_id)].is_sheared());
    assert_eq!(app.drops[0].stack,wool);
    // Abrir portão por interação e andar até a baia dos pais pelos controles reais.
    let gate=IVec3::new(7,app.player.pos.y.round()as i32,10);
    let aim=|app:&mut App,to:Vec3|{
        let d=to-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    app.survival.inventory.selected=8;
    aim(&mut app,Vec3::new(7.5,gate.y as f32+0.8,10.5));
    app.use_right(true);
    assert!(crate::block::gate_info(app.world.get_block(gate)).is_some_and(|(open,_)|open));
    app.player.yaw=-std::f32::consts::FRAC_PI_2;app.player.pitch=0.;
    app.keys.insert(KeyCode::KeyW);
    let mut crossed=false;
    for _ in 0..40{
        app.update(0.05);
        if app.player.pos.x>=8.5{crossed=true;break;}
    }
    app.keys.clear();assert!(crossed,"entrada na baia: {:?}",app.player.pos);
    app.survival.inventory.selected=2;
    assert_eq!(app.held_stack().unwrap().item,ITEM_WHEAT);
    // Escolher uma posição válida da própria baia para mirar cada pai,
    // sem injetar alimento ou estado de reprodução diretamente.
    for id in [red_id,yellow_id] {
        let pos=app.mobs[index(&app,id)].pos;
        let mut clear=false;
        for (dx,dz) in [(0.,2.0),(2.0,0.),(0.,-2.0),(-2.0,0.),(0.,1.5)]{
            let feet=Vec3::new((pos.x+dx).clamp(8.45,12.55),pos.y,(pos.z+dz).clamp(3.45,12.55));
            let old=app.player;
            app.player=Player::new(feet);aim(&mut app,pos+Vec3::new(0.,0.8,0.));
            let hit=nearest_mob_hit(&app.mobs,app.player.eye(),app.player.look_dir(),4.);
            if hit.is_some_and(|(i,d)|app.mobs[i].id==id
                &&raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).is_none_or(|h|h.distance>=d)){
                clear=true;break;
            }
            app.player=old;
        }
        assert!(clear,"pai {id} sem mira livre na baia");
        app.use_right(true);app.use_right(true);
    }
    assert_eq!(app.held_stack().unwrap().count,6);
    let mut baby_id=None;
    for _ in 0..180{
        app.update(0.05);
        if let Some(baby)=app.mobs.iter().find(|m|m.kind==MobKind::Sheep&&m.is_juvenile()&&m.wool_color()==C::Orange){
            baby_id=Some(baby.id);break;
        }
    }
    let baby_id=baby_id.expect("cruzamento vermelho/amarelo não gerou cria laranja");
    assert_eq!(app.mobs.iter().filter(|m|m.kind==MobKind::Sheep&&m.is_juvenile()).count(),1);
    assert!(app.save_game());app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    let baby=&app.mobs[index(&app,baby_id)];
    assert!(baby.is_juvenile());assert_eq!(baby.wool_color(),C::Orange);
    assert_eq!(app.mobs[index(&app,white_id)].wool_color(),C::Blue);
    let wool_units=app.survival.inventory.count_item(C::Blue.wool())+
        app.drops.iter().filter(|d|d.stack.item==C::Blue.wool()).map(|d|u32::from(d.stack.count)).sum::<u32>();
    assert_eq!(wool_units,u32::from(wool.count));
    println!("GENERAL_SHEEP_PREPARED_APP_OK dye=1 shears=1 wool=1 gate_walk=1 wheat=2 orange=1 reopens=2 before_save_unchanged=1");
}

// Shared livestock App test module, exercising the same curral input path.
#[test]
fn rabbit_dandelion_app_attract_breed_grow_reopen() {
    use crate::{breeding::{self,AnimalAge},dye_palette::DANDELION_ITEM,
        item::{ITEM_CARROT,ITEM_GOLDEN_CARROT,ITEM_FLOWER},mobs::MobState};
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new(95);
    for x in 3..=13 {for z in 3..=13 {
        app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);
    }}
    app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.ui_open=false;
    app.survival.mode=GameMode::Survival;
    app.player=Player::new(Vec3::new(8.5,150.,11.0));
    let a=Vec3::new(7.8,150.,8.5);let b=Vec3::new(9.2,150.,8.5);
    app.mobs=vec![Mob::new(MobKind::Rabbit,a,117),Mob::new(MobKind::Rabbit,b,119)];
    for (slot,food) in [DANDELION_ITEM,ITEM_CARROT,ITEM_GOLDEN_CARROT,ITEM_FLOWER].into_iter().enumerate(){
        app.survival.inventory.slots[slot]=Some(ItemStack::new(&app.items,food,4));
    }
    for (slot,food) in [DANDELION_ITEM,ITEM_CARROT,ITEM_GOLDEN_CARROT,ITEM_FLOWER].into_iter().enumerate(){
        let mut animals=app.mobs.clone();
        let initial=(animals[0].pos-app.player.pos).length();
        for _ in 0..10{
            crate::mobs::update_mobs_weather_with_plate_probe(&mut animals,&app.world,app.player.pos,true,1.,0.05,false,Some(food),|_|{});
        }
        assert_eq!(animals[0].state==MobState::FollowFood,slot!=3);
        if slot!=3 {assert!((animals[0].pos-app.player.pos).length()<initial);}
    }
    let aim=|app:&mut App,id:u64|{
        let mob=app.mobs.iter().find(|m|m.id==id).unwrap();
        let p=mob.pos+Vec3::new(0.,mob.def().height*0.5,0.);
        let v=p-app.player.eye();
        app.player.yaw=(-v.x).atan2(-v.z);app.player.pitch=v.y.atan2(v.x.hypot(v.z));
        assert_eq!(nearest_mob_hit(&app.mobs,app.player.eye(),app.player.look_dir(),4.).map(|(i,_)|app.mobs[i].id),Some(id));
    };
    app.survival.inventory.selected=0;
    aim(&mut app,117);app.use_right(true);app.use_right(true);
    aim(&mut app,119);app.use_right(true);app.use_right(true);
    assert_eq!(app.held_stack().unwrap().count,2);
    app.survival.inventory.selected=3;
    for _ in 0..180 {
        app.update(0.05);
        if app.mobs.iter().any(|m|m.kind==MobKind::Rabbit&&m.is_juvenile()){break;}
    }
    let babies:Vec<_>=app.mobs.iter().filter(|m|m.kind==MobKind::Rabbit&&m.is_juvenile()).collect();
    assert_eq!(babies.len(),1);
    let baby_id=babies[0].id;
    // Birth starts at a parent's feet. Keep updating AI with no food lure
    // until the young animal has an unobstructed interaction ray.
    let mut clear=false;
    'wait: for _ in 0..240 {
        let pos=app.mobs.iter().find(|m|m.id==baby_id).unwrap().pos;
        for (dx,dz) in [(0.,1.6),(1.6,0.),(0.,-1.6),(-1.6,0.)] {
            app.player=Player::new(pos+Vec3::new(dx,0.,dz));
            let d=pos+Vec3::new(0.,0.15,0.)-app.player.eye();
            app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
            if nearest_mob_hit(&app.mobs,app.player.eye(),app.player.look_dir(),4.)
                .is_some_and(|(i,d)|app.mobs[i].id==baby_id &&
                    raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).is_none_or(|h|h.distance>=d)){
                clear=true;break 'wait;
            }
        }
        app.update(0.05);
    }
    assert!(clear);
    app.survival.inventory.selected=0;
    let left=|app:&App|match breeding::age(app.mobs.iter().find(|m|m.id==baby_id).unwrap(),app.farm_clock){
        AnimalAge::Juvenile{until}=>until-app.farm_clock,_=>panic!("not juvenile")
    };
    let before=left(&app);app.use_right(true);
    let after=left(&app);
    assert_eq!(before-after,((before/20)as f32*0.1)as u64*20);
    assert_eq!(app.held_stack().unwrap().count,1);
    app.survival.mode=GameMode::Creative;app.use_right(true);
    assert_eq!(app.held_stack().unwrap().count,1);
    assert!(left(&app)<after);
    app.survival.mode=GameMode::Survival;
    let remaining=left(&app);
    let dir=std::env::temp_dir().join(format!("techcraft-rabbit-dandelion-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA coelhos".into(),slug:"qa-coelhos".into(),dir:dir.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game());app.load_save_from(&path).unwrap();
    assert_eq!(left(&app),remaining);
    assert_eq!(app.survival.inventory.count_item(DANDELION_ITEM),1);
    assert_eq!(app.mobs.iter().filter(|m|m.kind==MobKind::Rabbit&&m.is_juvenile()).count(),1);
    std::fs::remove_dir_all(dir).unwrap();
    println!("RABBIT_DANDELION_APP_OK attraction=3 generic_rejected=1 adults=2 baby=1 survival_growth=1 creative_growth=1 reopened=1");
}

#[test]
fn farm_new_foods_app_pig_chicken() {
    use crate::{breeding::{self,AnimalAge},item::{ITEM_CARROT,ITEM_POTATO,ITEM_BEETROOT,
        ITEM_SEEDS,ITEM_MELON_SEEDS,ITEM_PUMPKIN_SEEDS,ITEM_BEETROOT_SEEDS,ITEM_WHEAT},
        mobs::MobState};
    let mut pairs=0;
    for (kind,first,second,old,wrong) in [
        (MobKind::Pig,ITEM_POTATO,ITEM_BEETROOT,vec![ITEM_CARROT],ITEM_BEETROOT_SEEDS),
        (MobKind::Chicken,ITEM_PUMPKIN_SEEDS,ITEM_BEETROOT_SEEDS,vec![ITEM_SEEDS,ITEM_MELON_SEEDS],ITEM_BEETROOT),
    ]{
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(96);
        for x in 3..=13 {for z in 3..=13 {
            app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);
        }}
        app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.ui_open=false;
        app.survival.mode=GameMode::Survival;
        app.player=Player::new(Vec3::new(8.5,150.,11.0));
        let a=Vec3::new(7.8,150.,8.5);let b=Vec3::new(9.2,150.,8.5);
        app.mobs=vec![Mob::new(kind,a,217),Mob::new(kind,b,219)];
        let accepted=std::iter::once(first).chain(std::iter::once(second)).chain(old);
        for food in accepted.chain([wrong,ITEM_WHEAT]){
            let expects=food!=wrong&&food!=ITEM_WHEAT;
            assert_eq!(breeding::accepts_food(kind,food),expects);
            let mut animals=app.mobs.clone();
            for _ in 0..10{
                crate::mobs::update_mobs_weather_with_plate_probe(&mut animals,&app.world,app.player.pos,true,1.,0.05,false,Some(food),|_|{});
            }
            assert_eq!(animals[0].state==MobState::FollowFood,expects);
            if expects {assert!((animals[0].pos-app.player.pos).length()<(a-app.player.pos).length());}
        }
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,first,3));
        app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,second,3));
        app.survival.inventory.slots[2]=Some(ItemStack::new(&app.items,wrong,3));
        let aim=|app:&mut App,id:u64|{
            let mob=app.mobs.iter().find(|m|m.id==id).unwrap();
            let target=mob.pos+Vec3::new(0.,mob.def().height*0.5,0.)-app.player.eye();
            app.player.yaw=(-target.x).atan2(-target.z);
            app.player.pitch=target.y.atan2(target.x.hypot(target.z));
            assert_eq!(nearest_mob_hit(&app.mobs,app.player.eye(),app.player.look_dir(),4.).map(|(i,_)|app.mobs[i].id),Some(id));
        };
        app.survival.inventory.selected=0;
        aim(&mut app,217);app.use_right(true);app.use_right(true);
        assert_eq!(app.held_stack().unwrap().count,2);
        app.survival.inventory.selected=1;
        aim(&mut app,219);app.use_right(true);app.use_right(true);
        assert_eq!(app.held_stack().unwrap().count,2);
        app.survival.inventory.selected=2;
        for _ in 0..180{
            app.update(0.05);
            if app.mobs.iter().any(|m|m.kind==kind&&m.is_juvenile()){break;}
        }
        assert_eq!(app.mobs.iter().filter(|m|m.kind==kind&&m.is_juvenile()).count(),1);
        assert!(app.mobs.iter().filter(|m|m.kind==kind&&!m.is_juvenile()).all(|m|matches!(m.breeding,AnimalAge::Cooldown{..})));
        let dir=std::env::temp_dir().join(format!("techcraft-farm-foods-{}-{pairs}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
        app.current_world=Some(crate::shell::WorldEntry{name:"QA alimentos".into(),slug:"qa-alimentos".into(),dir:dir.clone(),
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        assert!(app.save_game());app.load_save_from(&path).unwrap();
        assert_eq!(app.survival.inventory.count_item(first),2);
        assert_eq!(app.survival.inventory.count_item(second),2);
        assert_eq!(app.mobs.iter().filter(|m|m.kind==kind&&m.is_juvenile()).count(),1);
        std::fs::remove_dir_all(dir).unwrap();
        pairs+=1;
    }
    println!("FARM_FOODS_APP_OK species=2 new_foods=4 old_foods=3 rejected=4 births=2 reopened=2");
}

#[test]
fn rabbit_hide_app_combat_drop_and_reopen() {
    use crate::item::{ITEM_RABBIT_HIDE,ITEM_DIAMOND_SWORD,ITEM_RAW_RABBIT};
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new(97);
    let pos=Vec3::new(8.5,150.,8.5);
    for x in 5..=11{for z in 5..=12{
        app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);
    }}
    app.player=Player::new(Vec3::new(8.5,150.,11.1));
    let target=pos+Vec3::new(0.,0.25,0.)-app.player.eye();
    app.player.yaw=(-target.x).atan2(-target.z);app.player.pitch=target.y.atan2(target.x.hypot(target.z));
    app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.ui_open=false;
    app.survival.mode=GameMode::Survival;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_DIAMOND_SWORD,1));
    app.survival.inventory.selected=0;
    let mut kills=0;let mut hides=0;
    // Deterministic seeds, actual attack route, not fabricated dropped items.
    for seed in 100..164{
        let mut rabbit=Mob::new(MobKind::Rabbit,pos,seed);rabbit.health=1.;
        app.mobs=vec![rabbit];app.attack_cooldown=0.;
        assert!(app.attack_tick());assert!(app.mobs.is_empty());
        kills+=1;
        hides=app.drops.iter().filter(|d|d.stack.item==ITEM_RABBIT_HIDE).map(|d|u32::from(d.stack.count)).sum::<u32>();
        if hides>=4{break;}
    }
    assert_eq!(hides,4);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_RAW_RABBIT).map(|d|u32::from(d.stack.count)).sum::<u32>(),kills);
    let dir=std::env::temp_dir().join(format!("techcraft-hide-app-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA pele".into(),slug:"qa-pele".into(),dir:dir.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game());app.load_save_from(&path).unwrap();
    let hides_after=app.drops.iter().filter(|d|d.stack.item==ITEM_RABBIT_HIDE).map(|d|u32::from(d.stack.count)).sum::<u32>();
    assert_eq!(hides_after,4);
    std::fs::remove_dir_all(dir).unwrap();
    println!("RABBIT_HIDE_APP_OK hides=4 dropped=1 reopened=1");
}

#[test]
#[ignore="requer a cena descartável de alimentos do curral"]
fn farm_foods_prepared_app_three_species(){
    use crate::dye_palette::DANDELION_ITEM;
    use crate::item::{ITEM_POTATO,ITEM_BEETROOT,ITEM_PUMPKIN_SEEDS,ITEM_BEETROOT_SEEDS};
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_FARM_FOOD_ROOT").unwrap());
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter()
        .find(|e|e.slug=="qa-alimentos-do-curral").unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    let y=app.player.pos.y;let mut parents=0;
    let aim=|app:&mut App,pos:Vec3|{let d=pos-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    for (pen,kind,slots) in [(0,MobKind::Rabbit,[0,0]),(1,MobKind::Pig,[1,2]),(2,MobKind::Chicken,[3,4])]{
        let cx=(4+4*pen)as f32+0.5;
        app.player=Player::new(Vec3::new(cx,y,10.5));
        app.survival.inventory.selected=8;
        let gate=IVec3::new(cx.floor()as i32,y as i32,8);
        aim(&mut app,Vec3::new(cx,y+0.8,8.5));app.use_right(true);
        assert_eq!(crate::block::gate_info(app.world.get_block(gate)),Some((true,0)));
        app.player.yaw=0.;app.player.pitch=0.;
        // The real Player collision/update walks through the open gate.
        // Only the App's animal clock is deferred until all pens have food.
        for _ in 0..60{app.player.update(&app.world,Vec3::new(0.,0.,-1.),false,false,0.05);if app.player.pos.z<7.4{break;}}
        assert!(app.player.pos.z<7.4);
        let ids:Vec<_>=app.mobs.iter().filter(|m|m.kind==kind&&m.farm_kept&&!m.is_juvenile()).map(|m|m.id).collect();
        assert_eq!(ids.len(),2);
        for (id,slot) in ids.into_iter().zip(slots){
            let mut clear=false;
            app.survival.inventory.selected=8;
            'find: for _ in 0..160{
                let m=app.mobs.iter().find(|m|m.id==id).unwrap();
                let pos=m.pos;let h=m.def().height;
                for length in [1.25,1.75,2.25]{
                    for (dx,dz) in [(0.,1.),(1.,0.),(0.,-1.),(-1.,0.),(0.707,0.707),(0.707,-0.707),(-0.707,0.707),(-0.707,-0.707)]{
                        let feet=Vec3::new((pos.x+dx*length).clamp(2.45,13.55),y,(pos.z+dz*length).clamp(2.45,13.55));
                        if crate::vehicle::blocked(&app.world,crate::vehicle::player_box(feet),true){continue;}
                        app.player=Player::new(feet);aim(&mut app,pos+Vec3::new(0.,h*0.5,0.));
                        if nearest_mob_hit(&app.mobs,app.player.eye(),app.player.look_dir(),4.)
                            .is_some_and(|(i,d)|app.mobs[i].id==id&&raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).is_none_or(|h|h.distance>=d)){
                            clear=true;break 'find;
                        }
                    }
                }
                app.update(0.05);
            }
            assert!(clear,"no clear ray parent {id}");
            app.survival.inventory.selected=slot;
            let count=app.held_stack().unwrap().count;app.use_right(true);app.use_right(true);
            assert_eq!(app.held_stack().unwrap().count,count-1);parents+=1;
        }
        app.survival.inventory.selected=8;
    }
    assert_eq!(parents,6);
    app.player=Player::new(Vec3::new(8.5,y,10.5));app.survival.inventory.selected=8;
    for _ in 0..180{
        app.update(0.05);
        if app.mobs.iter().filter(|m|m.is_juvenile()&&m.farm_kept).count()==3{break;}
    }
    for kind in [MobKind::Rabbit,MobKind::Pig,MobKind::Chicken]{
        assert_eq!(app.mobs.iter().filter(|m|m.kind==kind&&m.is_juvenile()&&m.farm_kept).count(),1);
    }
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
    assert!(app.save_game());app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    for kind in [MobKind::Rabbit,MobKind::Pig,MobKind::Chicken]{
        assert_eq!(app.mobs.iter().filter(|m|m.kind==kind&&m.is_juvenile()&&m.farm_kept).count(),1);
    }
    assert_eq!(app.survival.inventory.count_item(DANDELION_ITEM),6);
    for item in [ITEM_POTATO,ITEM_BEETROOT,ITEM_PUMPKIN_SEEDS,ITEM_BEETROOT_SEEDS]{assert_eq!(app.survival.inventory.count_item(item),7);}
    println!("GENERAL_FARM_FOODS_PREPARED_APP_OK gates=3 species=3 parents=6 babies=3 reopened=1 before_save_unchanged=1");
}
