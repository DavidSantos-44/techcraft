use jogo_voxel::{
    audio::Sound, block::{WATER, LAVA}, math::{IVec3,Vec3},
    swim_audio::SwimAudio, world::World,
};
fn pool()->World {
    let mut w=World::new(17);
    for x in 2..=13 { for y in 70..=73 { for z in 2..=9 {
        w.set_block_quiet(IVec3::new(x,y,z),WATER);
    } } }
    w
}
fn read(s:&mut SwimAudio,w:&World,feet:Vec3,moved:Vec3,paddling:bool,dt:f32)->Vec<Sound>{
    s.advance(w,feet,feet+Vec3::new(0.,1.62,0.),moved,paddling,dt).into_iter().flatten().collect()
}
#[test]
fn entrada_corpo_cabeca_saida_sem_repetir_ao_balancar_na_lamina(){
    let w=pool();let mut a=SwimAudio::default();let m=Vec3::ZERO;
    let dry=Vec3::new(1.5,72.65,5.5);
    let wade=Vec3::new(7.5,72.65,5.5);
    let dive=Vec3::new(7.5,71.8,5.5);
    for _ in 0..100 { assert!(read(&mut a,&w,dry,m,false,0.05).is_empty()); }
    assert!(read(&mut a,&w,wade,m,false,0.05).is_empty());
    assert_eq!(read(&mut a,&w,wade,m,false,0.05),[Sound::WaterSplash]);
    assert!(read(&mut a,&w,dive,m,false,0.05).is_empty());
    assert_eq!(read(&mut a,&w,dive,m,false,0.05),[Sound::UnderwaterEnter]);
    for i in 0..120 {
        let y=if i%2==0 {72.16} else {72.34};
        assert!(read(&mut a,&w,Vec3::new(7.5,y,5.5),m,false,0.01).is_empty());
    }
    assert!(read(&mut a,&w,wade,m,false,0.05).is_empty());
    assert_eq!(read(&mut a,&w,wade,m,false,0.05),[Sound::UnderwaterExit]);
    for _ in 0..30 {assert!(read(&mut a,&w,dry,m,false,0.05).is_empty());}
    read(&mut a,&w,wade,m,false,0.05);
    assert_eq!(read(&mut a,&w,wade,m,false,0.05),[Sound::WaterSplash]);
}
#[test]
fn nada_ao_reabrir_ou_teleportar_em_agua_e_lava(){
    let mut w=pool();w.set_block_quiet(IVec3::new(15,73,5),LAVA);
    let m=Vec3::ZERO;
    let mut a=SwimAudio::default();
    let dive=Vec3::new(7.5,71.8,5.5);
    let dry=Vec3::new(1.5,72.65,5.5);
    for _ in 0..30 {assert!(read(&mut a,&w,dive,m,false,0.05).is_empty());}
    a.reset();
    for _ in 0..30 {assert!(read(&mut a,&w,dry,m,false,0.05).is_empty());}
    assert!(read(&mut a,&w,dive,dive-dry,false,0.05).is_empty());
    for _ in 0..30 {assert!(read(&mut a,&w,dive,m,false,0.05).is_empty());}
    a.reset();
    for _ in 0..30 {assert!(read(&mut a,&w,Vec3::new(15.5,72.8,5.5),m,false,0.05).is_empty());}
}
#[test]
fn mesma_distancia_produz_mesmo_numero_de_bracadas_e_parado_nenhuma(){
    let w=pool(); let mut counts=Vec::new();
    for rate in [20,60,180] {
        let mut a=SwimAudio::default();
        let dt=1./rate as f32;
        let pos=Vec3::new(7.5,71.8,5.5);
        let mut total=vec![];
        for _ in 0..(2*rate) {total.extend(read(&mut a,&w,pos,Vec3::new(2.1*dt,0.,0.),true,dt));}
        for _ in 0..rate {assert!(read(&mut a,&w,pos,Vec3::ZERO,true,dt).is_empty());}
        for _ in 0..rate {assert!(read(&mut a,&w,pos,Vec3::new(0.3,0.,0.),false,dt).is_empty());}
        assert!(total.iter().all(|&x|x==Sound::SwimStroke));
        counts.push(total.len());
    }
    assert_eq!(counts,[2,2,2]);
}
