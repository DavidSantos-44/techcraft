use jogo_voxel::{
    anim::ViewmodelAnim,
    item::{ITEM_IRON_PICKAXE, ITEM_IRON_SWORD},
    math::Vec3,
    mob_model::rotate,
    viewmodel::{centro_braco_espada, ponto_cabo_espada, pose, sprite_atlas,
        Mascara, BRACO_ESPADA_PITCH, BRACO_ESPADA_YAW},
};

#[test]
fn cabo_do_sprite_procedural_esta_dentro_da_palma() {
    let atlas=sprite_atlas();
    let sword=&atlas.itens[&ITEM_IRON_SWORD];
    assert!(atlas.itens[&ITEM_IRON_PICKAXE].ponto_cabo.is_none());
    let cabo=sword.ponto_cabo.expect("sprite próprio possui cabo");
    let p=pose(sword.categoria);
    let mut anim=ViewmodelAnim::new();
    let mut clipped=0;
    for tick in 0..120 {
        if tick==30 {anim.trigger_equip();}
        if tick==60 {anim.trigger_land(1.);anim.trigger_swing();}
        let (o,r)=anim.transform();
        let grip=Vec3::new(p.pos[0]+o[0],p.pos[1]+o[1],p.pos[2]+o[2])
            +rotate(cabo,p.rot[0]+r[0],p.rot[1]+r[1],p.rot[2]+r[2]);
        let palm=centro_braco_espada(grip);
        let axis=rotate(Vec3::new(0.,0.,1.),BRACO_ESPADA_PITCH,BRACO_ESPADA_YAW,0.);
        let dist=(grip-palm).dot(axis);
        assert!((dist+0.235).abs()<1e-5);
        assert!((grip-(palm+axis*dist)).length()<1e-5);
        for aspect in [4./3.,16./9.,21./9.] {
            let f=1./35_f32.to_radians().tan();
            let ndc=|v:Vec3| Vec3::new(v.x*f/(-v.z*aspect),v.y*f/-v.z,v.z);
            assert!((ndc(grip)-ndc(palm-axis*0.235)).length()<1e-5);
            if ndc(grip).y < -1. {clipped+=1;}
        }
        anim.update(1./60.,if tick<55{0.}else{4.3},true);
    }
    println!("360 poses/aspectos; {clipped} amostras abaixo do quadro por política de pose #138, não alterada");
}

#[test]
fn mascara_local_sintetica_escolhe_pixel_opaco_do_cabo() {
    let mut pixels=[[0;4];256];
    pixels[14*16+5]=[40,60,80,255]; // cabo deslocado na fixture
    pixels[2*16+14]=[230,230,240,255]; // lâmina
    let m=Mascara::de_pixels(&pixels,16);
    assert_eq!(ponto_cabo_espada(&m,1.),Some(Vec3::new(-0.15625,-0.40625,0.)));
    pixels[14*16+5]=[0;4];
    assert!(ponto_cabo_espada(&Mascara::de_pixels(&pixels,16),1.).is_none());
}
