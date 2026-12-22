
use super::*;
use crate::item::{ITEM_DIAMOND,ITEM_STONE,ITEM_WHEAT,ITEM_SHULKER_BOX};
use std::hint::black_box;

const KINDS:[MobKind;18]=[
    MobKind::Pig,MobKind::Sheep,MobKind::Zombie,MobKind::PigZombie,
    MobKind::Villager,MobKind::Golem,MobKind::Enderman,MobKind::Blaze,
    MobKind::Spider,MobKind::Rabbit,MobKind::Ghast,MobKind::WitherSkeleton,
    MobKind::Skeleton,MobKind::Creeper,MobKind::Cow,MobKind::Chicken,
    MobKind::Squid,MobKind::GlowSquid,
];


thread_local!{
    static CLOCK:std::cell::Cell<Option<f32>>=const{std::cell::Cell::new(None)};
}
pub(super) fn clock()->Option<f32>{CLOCK.with(|c|c.get())}
struct ModeGuard{old_array:bool,old_clock:Option<f32>}
impl ModeGuard{
    fn new(array:bool,time:f32)->Self{
        Self{old_array:crate::mob_model::qa_face_array_replace(array),
             old_clock:CLOCK.with(|c|c.replace(Some(time)))}
    }
}
impl Drop for ModeGuard{
    fn drop(&mut self){
        crate::mob_model::qa_face_array_replace(self.old_array);
        CLOCK.with(|c|c.set(self.old_clock));
    }
}
fn frame(app:&mut App,array:bool,time:f32)->Vec<GpuVertex>{
    let _guard=ModeGuard::new(array,time);
    app.take_entity_frame(time)
}
fn bytes(v:&[GpuVertex])->&[u8]{bytemuck::cast_slice(v)}

fn scene(mobs:usize, drops:usize, all_front:bool)->App {
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new_dimension(132,Dimension::Infernal);
    app.player=Player::new(Vec3::new(8.5,80.,8.5));
    app.screen=ShellScreen::Playing;
    let eye=app.player.pos;
    let place=|index:usize,spacing:f32| {
        let x=(index%12) as f32*spacing-5.5*spacing;
        let z=if all_front { -16.-(index/12) as f32*2.5 } else {
            (index/12) as f32*3.5-13.
        };
        eye+Vec3::new(x,0.2+(index%7) as f32*0.2,z)
    };
    for i in 0..mobs {
        let pos=place(i,1.25);
        let mut m=Mob::new(KINDS[i%KINDS.len()],pos,(i as u64)*17+11);
        m.yaw=i as f32*0.27;
        m.walk_phase=i as f32*0.61;
        m.age=i as f32*0.13;
        m.vel=Vec3::new((i as f32*0.1).sin(),0.,(i as f32*0.13).cos());
        m.wander_dir=Vec3::new(0.45,0.6-(i%4) as f32*0.4,0.37).normalized();
        m.aggro_timer=if i%3==0{2.5}else{0.};
        m.attack_cooldown=if i%4==0{0.75}else{0.0};
        m.hurt_timer=if i%5==0{0.18}else{0.};
        app.world.set_block_quiet(pos.block_pos()+IVec3::new(0,-1,0),crate::block::STONE);
        if i%13==0 {
            app.world.set_block_quiet(pos.block_pos()+IVec3::new(1,0,0),crate::block::GLOWSTONE);
        }
        app.mobs.push(m);
    }
    let items=[ITEM_DIAMOND,ITEM_STONE,ITEM_WHEAT,ITEM_SHULKER_BOX];
    for i in 0..drops {
        let pos=place(i,0.9)+Vec3::new(0.,0.24,0.43);
        app.world.set_block_quiet(pos.block_pos()+IVec3::new(0,-1,0),crate::block::STONE);
        let mut drop=DroppedItem::new(ItemStack::new(&app.items,items[i%items.len()],1),pos,Vec3::ZERO);
        drop.age=i as f32*0.17;
        app.drops.push(drop);
        let mut orb=XpOrb::new(3,pos+Vec3::new(0.2,0.2,0.25));
        orb.age=i as f32*0.037;
        app.orbs.push(orb);
    }
    let chunks=app.world.chunk_positions();
    app.world.relight_positions(&chunks);
    app
}

#[test]
fn entity_face_array_model_fields_and_app_exact(){
    use crate::mob_model::{MobPart,MobFace,PartTex,EntitySheet,Feature};
    let sig=|f:&MobFace|{
        ([f.normal.x.to_bits(),f.normal.y.to_bits(),f.normal.z.to_bits()],
        f.corners.map(|v|[v.x.to_bits(),v.y.to_bits(),v.z.to_bits()]),
        f.tile,f.uvs.map(|v|v.map(f32::to_bits)),f.shade.to_bits())
    };
    let mut parts=vec![];
    for time in [0.,0.25,1.2,7.1]{
        parts.extend(crate::mob_model::dragon_parts(time));
        parts.extend(crate::mob_model::wither_parts(time,EntitySheet::WitherBoss));
        for tex in [PartTex::Tile{side:7,front:13},
            PartTex::Sheet{sheet:EntitySheet::Chest,uv:[0.,0.],size:[16.,8.,16.],mirror:true},
            PartTex::Flat{sheet:EntitySheet::Chest,rect:[1.,2.,7.,8.],mirror:false},
            PartTex::Flat{sheet:EntitySheet::Chest,rect:[1.,2.,7.,8.],mirror:true}]{
            parts.push(MobPart{
                min:Vec3::new(-0.31,-0.,-0.17),max:Vec3::new(0.91,0.65,0.41),
                tile:7,front_tile:13,tex,paint:[255;3],feature:Feature::None,
                pivot:Vec3::new(0.22,-0.13,0.42),pitch:time*0.6,yaw:time*0.2,roll:time*0.3,
            });
        }
    }
    for p in &parts{
        let make=|array|{
            let _guard=ModeGuard::new(array,0.);
            crate::mob_model::part_faces(p).map(|f|sig(&f))
        };
        assert_eq!(make(false),make(true));
    }
    let mut app=scene(108,144,false);
    let mut frames=0usize;
    for time in [0.0,0.41,3.3,9.2]{
        let baseline=frame(&mut app,false,time);
        let other=frame(&mut app,true,time);
        assert_eq!(bytes(&baseline),bytes(&other));
        app.recycle_entity_frame(other);
        app.recycle_entity_frame(baseline);
        frames+=1;
    }
    println!("ENTITY_FACE_ARRAY_APP_OK parts={} fields=1 flat=1 mirror=1 boss=1 modes=2 frames={frames} byte_equal=1",parts.len());
}
#[test]
fn entity_face_array_app_cap_exact(){
    let mut frames=0;
    let mut vertices=0usize;
    let mut distinct=std::collections::HashSet::new();
    for (all_front,mob_count,drop_count) in [(true,36,72),(false,54,96),(false,270,192)] {
        let mut app=scene(mob_count,drop_count,all_front);
        let mut previous:Option<Vec<GpuVertex>>=None;
        for time in [0.0,0.17,0.91,2.42,9.9,15.3] {
            for (i,m) in app.mobs.iter_mut().enumerate() {
                m.walk_phase+=time*0.13;
                m.yaw+=time*0.04;
                m.age+=time*0.06;
                if i%7==0 {m.hurt_timer=if time<1.{0.2}else{0.};}
            }
            let a=frame(&mut app,false,time);let b=frame(&mut app,true,time);
            assert_eq!(bytes(&a),bytes(&b));
            if mob_count==270 { assert!(a.len()>ENTITY_CAPACITY); }
            if let Some(previous)=previous.take() {assert_ne!(bytes(&a),bytes(&previous));}
            previous=Some(a.clone());
            for v in &a { distinct.insert(v.light.map(f32::to_bits)); }
            vertices+=a.len();frames+=1;
            app.recycle_entity_frame(a);app.recycle_entity_frame(b);
        }
    }
    assert!(distinct.len()>=3);
    println!("ENTITY_FACE_ARRAY_CAP_OK kinds=18 frames={frames} vertices={vertices} lights={} cap=1 byte_equal=1",distinct.len());
}

#[test]
#[ignore="benchmark CPU do passe real (não FPS)"]
fn entity_face_array_app_cpu_ab(){
    const REPEATS:usize=360;
    for (label,front) in [("all_front",true),("mixed",false)] {
        let mut app=scene(90,144,front);
        let width=std::mem::size_of::<GpuVertex>();
        let mut series=[Vec::new(),Vec::new()];
        let mut count=[0usize;2];
        // Execução real da preparação e reciclagem do mesmo App, sem
        // recorte/culling. Alterna ordem, aquece cache e fixa pose A=B.
        for i in 0..REPEATS+24 {
            let time=(i%120) as f32*0.031;
            for mode in [i%2,1-i%2] {
                let start=Instant::now();
                let v=frame(&mut app,mode==1,black_box(time));
                count[mode]=black_box(v.len()).min(ENTITY_CAPACITY)*width;
                app.recycle_entity_frame(v);
                let ns=start.elapsed().as_nanos();
                if i>=24 {series[mode].push(ns);}
            }
        }
        assert_eq!(count[0],count[1]);assert!(count[0]>500_000);
        for v in &mut series {v.sort_unstable();}
        let median=[series[0][REPEATS/2],series[1][REPEATS/2]];
        let p95=[series[0][REPEATS*95/100],series[1][REPEATS*95/100]];
        println!("ENTITY_FACE_ARRAY_CLEAN_CPU label={label} samples={REPEATS} bytes={},{} p50ns={},{} p95ns={},{}",
            count[0],count[1],median[0],median[1],p95[0],p95[1]);
    }
}

