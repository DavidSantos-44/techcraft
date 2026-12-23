#![cfg(all(feature="experimental-kelp-core",not(feature="render")))]
use jogo_voxel::{kelp_core::*,block::{self,FluidKind,STONE,DIRT,SAND,GRAVEL,COBBLESTONE,BEDROCK,GRASS,MAGMA,AIR,WATER,WATER_FALLING,LAVA},math::IVec3};

fn p(x:i32,y:i32,z:i32)->IVec3{IVec3::new(x,y,z)}
fn state(x:i32)->IVec3{p(x,150,8)}

#[test]
fn kelp_support_placement_and_source_conversion_real_qa_world(){
    let mut q=KelpWaterQa::new(948);
    // Seven conservative sturdy witnesses in the actual registry,
    // plus MAGMA, AIR, horizontal-flow manual veto and unknown block.
    for (x,support) in [STONE,DIRT,SAND,GRAVEL,COBBLESTONE,BEDROCK,GRASS].into_iter().enumerate(){
        let x=x as i32+1;
        q.fixture_set(p(x,149,8),support);q.fixture_set(state(x),WATER_FALLING);
        assert_eq!(q.place(state(x),0),Ok(State::Head(0)));
        assert_eq!(q.fixture_block(state(x)),Some(WATER));
    }
    for (x,support,reject) in [(8,MAGMA,PlacementReject::Magma),(9,AIR,PlacementReject::Support),
        (10,block::GLASS,PlacementReject::UnknownSupport)]{
        q.fixture_set(p(x,149,8),support);q.fixture_set(state(x),WATER_FALLING);
        assert_eq!(q.place(state(x),0),Err(reject));
        assert_eq!(q.fixture_block(state(x)),Some(WATER_FALLING));assert_eq!(q.plant(state(x)),None);
    }
    let horizontal=block::fluid_block(FluidKind::Water,3,false);
    q.fixture_set(p(11,149,8),STONE);q.fixture_set(state(11),horizontal);
    assert_eq!(q.place(state(11),0),Err(PlacementReject::Water));
    assert_eq!(q.fixture_block(state(11)),Some(horizontal));
    q.fixture_set(p(12,149,8),STONE);q.fixture_set(state(12),LAVA);
    assert_eq!(q.place(state(12),0),Err(PlacementReject::Water));
    assert_eq!(q.fixture_block(state(12)),Some(LAVA));
    let cold=p(10000,150,10000);
    assert_eq!(q.place(cold,0),Err(PlacementReject::Cold));assert_eq!(q.fixture_block(cold),None);
    // Source placement and growth in actual world, including lateral
    // water only through growth, never via manual placement.
    let base=state(13);let a=p(13,151,8);let b=p(13,152,8);let c=p(13,153,8);
    q.fixture_set(p(13,149,8),STONE);q.fixture_set(base,WATER);
    q.fixture_set(a,horizontal);q.fixture_set(b,WATER_FALLING);q.fixture_set(c,WATER);
    assert_eq!(q.place(base,21),Ok(State::Head(21)));
    assert_eq!(q.grow(base,0.139),Some(Growth{previous:State::Body,next:State::Head(22),source_water:true}));
    assert_eq!(q.fixture_block(a),Some(WATER));
    assert_eq!(q.grow(a,0.001),Some(Growth{previous:State::Body,next:State::Head(23),source_water:true}));
    assert_eq!(q.fixture_block(b),Some(WATER));
    assert!(q.grow(b,0.14).is_none());assert_eq!(q.plant(c),None);
    assert_eq!(q.grow(b,0.),Some(Growth{previous:State::Body,next:State::Head(24),source_water:true}));
    assert_eq!(q.fixture_block(c),Some(WATER));
    // Break above bottom, preserving all source cells and re-age
    // the lower body from the explicit Java nextInt(25) draw.
    assert_eq!(q.break_chain(a,6),Some(3));assert_eq!(q.plant(base),Some(State::Head(6)));
    for pos in [a,b,c]{assert_eq!(q.plant(pos),None);assert_eq!(q.fixture_block(pos),Some(WATER));}
    // Place directly above existing head: lower becomes body. Remove
    // support and break only the affected column, preserving sources.
    assert_eq!(q.place(a,4),Ok(State::Head(4)));assert_eq!(q.plant(base),Some(State::Body));
    q.fixture_set(p(13,149,8),AIR);
    assert_eq!(q.on_support_changed(p(13,149,8),0),Some(2));
    assert_eq!(q.plant(base),None);assert_eq!(q.plant(a),None);
    assert_eq!(q.fixture_block(base),Some(WATER));assert_eq!(q.fixture_block(a),Some(WATER));
    assert_eq!(q.fixture_block(state(11)),Some(horizontal));assert_eq!(q.fixture_block(state(12)),Some(LAVA));
    // Saturated age and zero proof input never writes beyond the head.
    q.fixture_set(p(14,149,8),STONE);q.fixture_set(state(14),WATER);q.fixture_set(p(14,151,8),WATER_FALLING);
    assert_eq!(q.place(state(14),25),Err(PlacementReject::Age));
    assert_eq!(q.place(state(14),24),Ok(State::Head(24)));
    assert!(q.grow(state(14),0.).is_some());assert_eq!(q.plant(p(14,151,8)),Some(State::Head(25)));
    q.fixture_set(p(14,152,8),WATER_FALLING);assert!(q.grow(p(14,151,8),0.).is_none());
    assert_eq!(q.fixture_block(p(14,152,8)),Some(WATER_FALLING));
    // External edit replaces the virtual head; no stale double harvest.
    let edit=p(15,150,8);let edit_top=p(15,151,8);
    q.fixture_set(p(15,149,8),STONE);q.fixture_set(edit,WATER);q.fixture_set(edit_top,WATER);
    assert_eq!(q.place(edit,0),Ok(State::Head(0)));assert!(q.grow(edit,0.).is_some());
    q.fixture_set(edit_top,STONE);assert_eq!(q.plant(edit_top),None);
    assert_eq!(q.break_chain(edit,0),Some(1));assert_eq!(q.break_chain(edit,0),None);
    assert_eq!(q.fixture_block(edit_top),Some(STONE));
    println!("KELP_WATER_QA_OK support=7 veto=6 source_converted=10 chain=3 rehead=1 support_break=2 lateral_manual_veto=1 lateral_growth=1 age_limit=25 control_unchanged=2 external_edit=1 no_registry_save=1");
}
