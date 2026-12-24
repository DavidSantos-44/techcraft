use std::collections::HashMap;
use jogo_voxel::{
    block::{wire_block, wire_power, BUTTON_OFF, BUTTON_ON, REDSTONE_LAMP_OFF, REDSTONE_LAMP_ON, STONE},
    math::IVec3, redstone::Redstone,
    save::{game_from_bytes, game_to_bytes_extras, SaveExtras},
    world::World,
};
fn p(x:i32)->IVec3 { IVec3::new(x,80,8) }

#[test]
fn clique_no_botao_ja_aceso_nao_estende_pulso_apos_reabrir() {
    let (button,wire,lamp)=(p(15),p(16),p(17));
    let mut w=World::new(42);
    let mut red=Redstone::new();
    for pos in [button,wire,lamp] { w.set_block_quiet(pos+IVec3::new(0,-1,0),STONE); }
    w.set_block_quiet(button,BUTTON_OFF);
    w.set_block_quiet(wire,wire_block(0));
    w.set_block_quiet(lamp,REDSTONE_LAMP_OFF);
    assert!(red.press_button(&mut w,button));
    for _ in 0..3 { red.tick(&mut w,0.25); }
    assert_eq!(w.get_block(lamp),REDSTONE_LAMP_ON);
    assert_eq!(wire_power(w.get_block(wire)),Some(15));
    let extras=SaveExtras {
        furnaces:&HashMap::new(), chests:&HashMap::new(), button_timers:red.button_timers(),
        enchanting:&HashMap::new(), anvils:&HashMap::new(), tech:None, village:None,
        endgame:None, structures:None, brewing:None, wither:None, beacons:None,
    };
    let restored=game_from_bytes(&game_to_bytes_extras(&w,None,&extras)).unwrap();
    let mut w=restored.world;
    let mut red=Redstone::new();
    red.restore_button_timers(restored.button_timers);
    red.revalidate_loaded_powered_rails(&w);
    red.tick(&mut w,0.);
    assert_eq!(red.button_timers()[&button],0.25);
    let pending=red.pending();
    for _ in 0..10 { assert!(!red.press_button(&mut w,button)); }
    assert_eq!(red.pending(),pending);
    assert_eq!(red.button_timers()[&button],0.25);
    red.tick(&mut w,0.25);
    assert_eq!(w.get_block(lamp),REDSTONE_LAMP_OFF,
        "a segunda interação não deve sustentar o pulso depois do prazo original");
    assert_eq!(w.get_block(button),BUTTON_OFF);
    assert_eq!(wire_power(w.get_block(wire)),Some(0));
    assert!(red.button_timers().is_empty());
    assert!(red.press_button(&mut w,button));
    red.tick(&mut w,0.);
    assert_eq!(w.get_block(button),BUTTON_ON);
    assert_eq!(w.get_block(lamp),REDSTONE_LAMP_ON);
    assert_eq!(red.button_timers()[&button],1.);
}
