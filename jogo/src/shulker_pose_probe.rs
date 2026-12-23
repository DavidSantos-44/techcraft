//! Diagnostic only: independently verified Java 1.21.1 geometry.
//! No BlockIds, save extension, renderer or game behavior are modified here.
use crate::{math::{IVec3,Aabb,Vec3},world::World};
type Bounds=([f64;3],[f64;3]);

fn direction(machine_face:u8)->Option<[i32;3]>{
    if machine_face>=6{return None;}
    let n=crate::observer::offset(machine_face);Some([n.x,n.y,n.z])
}
fn planned_dispenser_face(machine_face:u8,below_is_air:bool)->Option<u8>{
    direction(machine_face)?;
    Some(if below_is_air{machine_face}else{4})
}
fn delta_box(dir:[i32;3],from:f32,to:f32)->Bounds{
    assert!(dir.iter().filter(|&&x|x!=0).count()==1&&dir.iter().all(|&x|(-1..=1).contains(&x)));
    let near=f64::from(from.min(to));let far=f64::from(from.max(to));
    let mut lo=[0.;3];let mut hi=[1.;3];
    for axis in 0..3{
        // Unit cube expanded in the facing direction by far; contracted
        // from the opposite side by (1+near). Negative contraction moves
        // the minimum edge, positive contraction moves the maximum edge.
        match dir[axis]{
            1=>{lo[axis]+=1.+near;hi[axis]+=far;}
            -1=>{lo[axis]-=far;hi[axis]-=1.+near;}
            _=>{}
        }
    }
    (lo,hi)
}
fn collision_body(dir:[i32;3],progress:f32)->Bounds{delta_box(dir,-1.,0.5*progress)}
fn open_clearance(dir:[i32;3])->Bounds{
    let (mut lo,mut hi)=delta_box(dir,0.,0.5);
    for axis in 0..3{lo[axis]+=1e-6;hi[axis]-=1e-6;}(lo,hi)
}
fn world_bounds(p:IVec3,b:Bounds)->Aabb{
    let coord=[p.x,p.y,p.z];
    let v=|x:[f64;3]|Vec3::new((f64::from(coord[0])+x[0])as f32,(f64::from(coord[1])+x[1])as f32,(f64::from(coord[2])+x[2])as f32);
    Aabb{min:v(b.0),max:v(b.1)}
}
fn sweep_clear_blocks(world:&World,p:IVec3,facing:u8)->bool{
    let Some(n)=direction(facing)else{return false;};
    let front=p+IVec3::new(n[0],n[1],n[2]);
    world.is_resident(p) && world.is_resident(front)
        && !crate::physics::aabb_collides(world,world_bounds(p,open_clearance(n)))
}

#[test]
fn shulker_java_direction_and_fixed_clearance_geometry(){
    // Independent expected boxes in TechCraft face order N,S,E,W,UP,DOWN.
    let vectors=[[0,0,-1],[0,0,1],[1,0,0],[-1,0,0],[0,1,0],[0,-1,0]];
    let full_open=[
        ([0.,0.,-0.5],[1.,1.,1.]),([0.,0.,0.],[1.,1.,1.5]),
        ([0.,0.,0.],[1.5,1.,1.]),([-0.5,0.,0.],[1.,1.,1.]),
        ([0.,0.,0.],[1.,1.5,1.]),([0.,-0.5,0.],[1.,1.,1.]),
    ];
    let clearance=[
        ([0.,0.,-0.5],[1.,1.,0.]),([0.,0.,1.],[1.,1.,1.5]),
        ([1.,0.,0.],[1.5,1.,1.]),([-0.5,0.,0.],[0.,1.,1.]),
        ([0.,1.,0.],[1.,1.5,1.]),([0.,-0.5,0.],[1.,0.,1.]),
    ];
    for face in 0..6u8{
        let d=direction(face).unwrap();assert_eq!(d,vectors[face as usize]);
        assert_eq!(planned_dispenser_face(face,true),Some(face));assert_eq!(planned_dispenser_face(face,false),Some(4));
        assert_eq!(collision_body(d,0.),([0.;3],[1.;3]));assert_eq!(collision_body(d,1.),full_open[face as usize]);
        assert_eq!(delta_box(d,0.,0.5),clearance[face as usize]);
        let (lo,hi)=open_clearance(d);
        let (expected_lo,expected_hi)=clearance[face as usize];
        for i in 0..3{assert_eq!(lo[i],expected_lo[i]+1e-6);assert_eq!(hi[i],expected_hi[i]-1e-6);}
        // Push uses unscaled raw animation delta, not collision half-travel.
        let (lo,hi)=delta_box(d,0.5,0.75);
        let axis=d.iter().position(|&x|x!=0).unwrap();
        assert_eq!(hi[axis]-lo[axis],0.25);
        assert_eq!(delta_box(d,0.75,0.5),(lo,hi));
    }
    assert_eq!(planned_dispenser_face(6,true),None);
    // Vanilla float accumulation reaches clamped open/closed in ten ticks.
    let mut progress=0.0f32;let mut forward=0;let mut backward=0;
    while progress<1. {progress=(progress+0.1).min(1.);forward+=1;assert!(forward<=11);}
    while progress>0. {progress=(progress-0.1).max(0.);backward+=1;assert!(backward<=11);}
    assert_eq!((forward,backward),(10,10));
    println!("SHULKER_POSE_GEOMETRY_OK directions=6 placements=12 full=6 protrusions=6 epsilon=1e-6 open_ticks=10 close_ticks=10 raw_push=6");
}

#[test]
fn shulker_java_front_clearance_real_voxel_shapes(){
    use crate::block::{AIR,STONE,STONE_SLAB_TOP,STONE_SLAB_BOTTOM,SHULKER_BOX_QA};
    let p=IVec3::new(8,160,8);let mut world=World::new(781);
    for x in 6..=10{for y in 158..=162{for z in 6..=10{world.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    world.set_block_quiet(p,SHULKER_BOX_QA);
    let mut refused=0;let mut allowed=0;
    for face in 0..6u8{
        let front=p+crate::observer::offset(face);
        assert!(sweep_clear_blocks(&world,p,face));allowed+=1;
        world.set_block_quiet(front,STONE);
        assert!(!sweep_clear_blocks(&world,p,face));refused+=1;
        for (block,pass) in [(STONE_SLAB_BOTTOM,face==5),(STONE_SLAB_TOP,face==4)]{
            world.set_block_quiet(front,block);
            assert_eq!(sweep_clear_blocks(&world,p,face),pass,"face {face} block {block:?}");
            if pass{allowed+=1}else{refused+=1;}
        }
        world.set_block_quiet(front,AIR);
    }
    assert_eq!((allowed,refused),(8,16));
    println!("SHULKER_POSE_SHAPES_OK actual_world=1 faces=6 allowed=8 blocked=16 legacy_body=1 entity_not_claimed=1");
}

#[test]
fn shulker_java_lid_model_travel_twist(){
    // Java renderer's model-space pivot travels from 24 to 16 pixels,
    // at the same interpolated progress as the 270-degree local-Y twist.
    let expected_pixels=[24.,22.,20.,18.,16.];
    let expected_deg=[0.,67.5,135.,202.5,270.];
    for i in 0..5{
        let p=(i as f32)*0.25;
        let pivot=24.-p*0.5*16.;
        let radians=270.*p*0.01745329238474369f32;
        assert_eq!(pivot,expected_pixels[i]);assert!((radians.to_degrees()-expected_deg[i]).abs()<0.0001);
        assert_eq!((24.-pivot)/16.,0.5*p);
    }
    // Independent basis projection for the lid translation, not a
    // replacement texture or a claim about GPU model/UV fidelity.
    for face in 0..6u8{
        let n=direction(face).unwrap();
        let direction_length=(n[0]*n[0]+n[1]*n[1]+n[2]*n[2])as f32;
        assert_eq!(direction_length,1.);
        let translation=n.map(|v|v as f32*0.5);
        assert_eq!(translation.iter().map(|v|v*v).sum::<f32>(),0.25);
    }
    println!("SHULKER_POSE_LID_OK keyframes=5 travel_pixels=8 travel_blocks=0.5 twist_degrees=270 directions=6 no_gpu_claim=1");
}
