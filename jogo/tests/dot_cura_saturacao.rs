use jogo_voxel::{
    item::{ItemRegistry,ItemStack,ITEM_COOKED_BEEF},
    math::Vec3, save::{game_from_bytes,game_to_bytes,PlayerSave,SAVE_VERSION_FOOD_EXHAUSTION},
    survival::{GameMode,SurvivalState}, world::World,
};
fn paced(p:&mut SurvivalState,n:usize,hz:f32){
    for _ in 0..n {p.tick(1.0/hz);}
}
fn injured(hunger:f32,saturation:f32)->SurvivalState {
    let mut p=SurvivalState::new();
    p.health=10.0;p.hunger=hunger;p.saturation=saturation;p
}
#[test]
fn apos_comer_cura_rapida_a_20_60_e_180_hz_sem_mudar_vida_cheia(){
    let r=ItemRegistry::new();
    for hz in [20,60,180]{
        let mut p=injured(12.0,0.0);
        p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_COOKED_BEEF,1));
        assert!(p.eat_selected(&r));
        assert_eq!(p.hunger,20.0);
        assert!((p.saturation-12.8).abs()<1e-6);
        paced(&mut p,hz/2-1,hz as f32);
        assert_eq!(p.health,10.0);
        paced(&mut p,1,hz as f32);
        assert_eq!(p.health,11.0);
        assert_eq!((p.hunger,p.exhaustion),(20.0,2.0));
        assert!((p.saturation-11.8).abs()<1e-6);
        paced(&mut p,hz/2,hz as f32);
        assert_eq!(p.health,12.0);
        assert_eq!((p.hunger,p.exhaustion),(20.0,0.0));
        assert!((p.saturation-9.8).abs()<1e-6);
        let mut idle=SurvivalState::new();
        paced(&mut idle,hz*10,hz as f32);
        assert_eq!((idle.health,idle.hunger,idle.saturation,idle.exhaustion),(20.,20.,5.,0.));
    }
}
#[test]
fn parcela_de_saturacao_custa_proporcionalmente_e_ramo_lento_nao_acelera(){
    let mut low=injured(20.0,3.0);
    low.tick(0.5);
    assert_eq!((low.health,low.hunger,low.saturation,low.exhaustion),(10.5,20.,3.,3.));
    for (hunger,saturation) in [(19.,5.),(20.,0.)] {
        let mut slow=injured(hunger,saturation);
        for _ in 0..79 {slow.tick(0.05);}
        assert_eq!(slow.health,10.);
        slow.tick(0.05);
        assert_eq!(slow.health,11.);
    }
    let mut creative=injured(20.,5.);
    creative.mode=GameMode::Creative;
    paced(&mut creative,120,60.);
    assert_eq!((creative.health,creative.saturation,creative.exhaustion),(10.,5.,0.));
}
#[test]
fn estado_da_comida_e_cura_reabre_preservando_exaustao(){
    let w=World::new(17);
    let mut p=injured(20.0,8.0);
    p.tick(0.5);
    let at=Vec3::new(3.5,90.,3.5);
    let saved=PlayerSave::new(at,0.,0.,at,p);
    let bytes=game_to_bytes(&w,Some(&saved),&Default::default());
    let back=game_from_bytes(&bytes).unwrap();
    assert_eq!(back.versao,SAVE_VERSION_FOOD_EXHAUSTION);
    let mut loaded=back.player.unwrap();
    assert_eq!(game_to_bytes(&back.world,Some(&loaded),&Default::default()),bytes);
    let p=&mut loaded.survival;
    // Exaustão parcial agora persiste junto com vida, fome e saturação.
    // Próximo pulso custa seis pontos; os dois já acumulados completam oito.
    assert_eq!((p.health,p.hunger,p.saturation,p.exhaustion),(11.,20.,7.,2.));
    p.tick(0.5);
    assert_eq!((p.health,p.hunger,p.saturation,p.exhaustion),(12.,20.,5.,0.));
    println!("REGEN_EXHAUSTION_REOPEN_OK pending=2 saturation_after=5 exhaustion_after=0");
}

#[test]
fn comida_nao_transforma_espera_lenta_em_enxurrada_de_pulsos() {
    let r=ItemRegistry::new();
    let mut p=injured(19.0,7.0);
    paced(&mut p,70,20.0);
    assert_eq!(p.health,10.);
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_COOKED_BEEF,1));
    assert!(p.eat_selected(&r));
    p.tick(0.05);
    assert_eq!(p.health,11., "espera antiga só pode adiantar um pulso");
    p.tick(0.05);
    assert_eq!(p.health,11.);
}
