use jogo_voxel::{
    block::{shape_boxes,trapdoor_block,trapdoor_bounds,STONE},
    math::{IVec3,Vec3},raycast::{raycast,raycast_collision,raycast_selection,raycast_solid},world::World,
};
const CELL:IVec3=IVec3::new(-16,81,8);
fn pos(x:f32,y:f32,z:f32)->Vec3 {Vec3::new(CELL.x as f32+x,CELL.y as f32+y,CELL.z as f32+z)}
#[test]
fn faces_reais_no_interior_servem_normais_para_colocacao() {
    let mut w=World::new(42);
    for (top,open,facing,dir,normal) in [
        (false,false,3,Vec3::new(0.,-1.,0.),IVec3::new(0,1,0)),
        (true,false,3,Vec3::new(0.,1.,0.),IVec3::new(0,-1,0)),
        (false,true,0,Vec3::new(0.,0.,-1.),IVec3::new(0,0,1)),
        (true,true,1,Vec3::new(0.,0.,1.),IVec3::new(0,0,-1)),
        (false,true,2,Vec3::new(1.,0.,0.),IVec3::new(-1,0,0)),
        (true,true,3,Vec3::new(-1.,0.,0.),IVec3::new(1,0,0)),
    ] {
        let id=trapdoor_block(top,open,facing);
        w.set_block_quiet(CELL,id);
        assert_eq!(shape_boxes(id),vec![trapdoor_bounds(id).unwrap()]);
        let eye=pos(0.5,0.5,0.5);
        assert!(raycast_selection(&w,eye,dir,0.30).is_none());
        let hit=raycast_selection(&w,eye,dir,0.32).unwrap();
        assert_eq!((hit.block,hit.normal,hit.place_pos()),(CELL,normal,CELL+normal));
        assert!((hit.distance-5./16.).abs()<1e-5);
        let collision=raycast_collision(&w,eye,dir,0.32).unwrap();
        assert_eq!((collision.block,collision.normal),(CELL,normal));
    }
}
#[test]
fn vao_respeita_alcance_e_conserva_raios_legados() {
    for (top,open,facing) in [(false,false,3),(true,false,3),(false,true,3),(true,true,2)] {
        let mut w=World::new(42);
        w.set_block_quiet(CELL,trapdoor_block(top,open,facing));
        let behind=CELL+IVec3::new(0,0,-1);
        // Garante vizinho residente antes de lançar um raio físico.
        w.set_block_quiet(behind,STONE);
        let eye=pos(0.5,0.5,2.5);
        let dir=Vec3::new(0.,0.,-1.);
        assert_eq!(raycast(&w,eye,dir,6.).unwrap().block,CELL);
        assert_eq!(raycast_solid(&w,eye,dir,6.).unwrap().block,CELL);
        assert_eq!(raycast_collision(&w,eye,dir,6.).unwrap().block,behind);
        assert!(raycast_selection(&w,eye,dir,2.49).is_none());
        assert_eq!(raycast_selection(&w,eye,dir,2.5).unwrap().block,behind);
    }
}
