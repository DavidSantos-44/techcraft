use jogo_voxel::{anim::ViewmodelAnim,item::{ITEM_IRON_SWORD,ITEM_IRON_PICKAXE},math::Vec3,
    mob_model::rotate,viewmodel::{pivote_espada,pose,sprite_atlas}};

fn project(v:Vec3, aspect:f32) -> (f32,f32) {
    let f=1.0/(35_f32.to_radians().tan()*-v.z);
    (v.x*f/aspect,v.y*f)
}
#[test]
fn espada_em_posicao_neutra_sobe_sem_descolar_do_cabo() {
    let atlas=sprite_atlas();
    let sprite=&atlas.itens[&ITEM_IRON_SWORD];
    let p=pose(sprite.categoria);
    let cabo=sprite.ponto_cabo.unwrap();
    assert!(atlas.itens[&ITEM_IRON_PICKAXE].ponto_cabo.is_none());
    let ponta=sprite.malha.iter().flat_map(|q| q.corners.iter())
        .max_by(|a,b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])))
        .map(|x| Vec3::new(x[0],x[1],0.)).unwrap();
    let mut anim=ViewmodelAnim::new();
    for t in 0..120 {
        if t==30 {anim.trigger_equip();}
        if t==60 {anim.trigger_swing();anim.trigger_land(1.);}
        let (offset,rotation)=anim.transform();
        let o=Vec3::new(p.pos[0]+offset[0],p.pos[1]+offset[1],p.pos[2]+offset[2]);
        let [x,y,z]=[p.rot[0]+rotation[0],p.rot[1]+rotation[1],p.rot[2]+rotation[2]];
        let (n,[a,b,c])=pivote_espada(o,[x,y,z],cabo);
        let grip=o+rotate(cabo,x,y,z);
        let grip_new=n+rotate(cabo,a,b,c);
        assert!((grip-grip_new).length()<1e-6);
        for aspect in [4./3.,16./9.,21./9.] {
            let (gx,gy)=project(grip,aspect);
            let slope=|tip:Vec3| {
                let(tx,ty)=project(tip,aspect);
                ((ty-gy).atan2((tx-gx)*aspect).to_degrees(),tx,ty)
            };
            let old=slope(o+rotate(ponta,x,y,z));
            let new=slope(n+rotate(ponta,a,b,c));
            if t==0 {
                println!("aspect={aspect:.3} ponta: anterior {:.2}°, nova {:.2}° NDC {:.3}/{:.3}",old.0,new.0,new.1,new.2);
                assert!((60.0..=83.0).contains(&new.0));
                assert!(new.0 > old.0+12.);
                assert!(new.1>0.03&&new.1<0.98&&new.2<0.0&&new.2>-0.8);
            }
        }
        anim.update(1./60.,if t<45 {0.} else {4.3},true);
    }
}
