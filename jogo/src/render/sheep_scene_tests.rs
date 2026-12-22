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
