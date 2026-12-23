#![cfg(feature="qa-nether-lava-save")]
use jogo_voxel::{block::{self,BlockId,FluidKind,LAVA,STONE,WATER},dimension::Dimension,fluid::FluidSystem,
    math::IVec3,save,world::World};
use std::collections::HashMap;
const SOURCE:IVec3=IVec3{x:8,y:100,z:8};
fn world(d:Dimension,on:bool)->World{
    let mut w=World::new_dimension(7,d);
    if on{assert!(w.enable_nether_lava_qa());}
    for x in -1..=17{for z in 0..=16{w.set_block_quiet(IVec3::new(x,99,z),STONE);}}
    w.set_block_quiet(SOURCE,LAVA);w
}
fn spread(w:&mut World,ticks:usize)->FluidSystem{
    let mut f=FluidSystem::new();f.notify(SOURCE);
    for _ in 0..ticks{f.tick(w,0.05);}
    f
}
fn levels(w:&World,n:i32,on:bool){
    for i in 1..=8{
        let b=w.get_block(SOURCE+IVec3::new(i,0,0));
        if i<=n{
            assert_eq!(block::fluid_info(b),Some((FluidKind::Lava,i as u8,false)));
            if on{
                assert_eq!(b.0,974+i as u16);assert_eq!(block::fluid_height(b),Some((8-i)as f32/9.));
                assert_eq!(w.registry.get(b).emission,15);
            }else{assert_eq!(b,block::fluid_block(FluidKind::Lava,i as u8,false));}
        }else{assert!(b.is_air(),"{i}: {b:?}");}
    }
}
fn crc32(b:&[u8])->u32{
    let mut c=!0u32;for &x in b{c^=u32::from(x);for _ in 0..8{c=(c>>1)^(0xedb88320&0u32.wrapping_sub(c&1));}}!c
}
fn reseal(mut b:Vec<u8>)->Vec<u8>{
    b.truncate(b.len()-4);let c=crc32(&b);b.extend_from_slice(&c.to_le_bytes());b
}
fn footer(b:&[u8])->usize{let f=b.len()-16;f-u32::from_le_bytes(b[f..f+4].try_into().unwrap())as usize}
#[test]
fn qa_lava_v113_real_solver_roundtrip_and_default_off(){
    for d in Dimension::ALL{
        let mut w=world(d,false);assert!(!w.nether_lava_qa());assert!(!w.enable_nether_lava_qa());
        spread(&mut w,240);levels(&w,3,false);
        let b=save::world_to_bytes(&w);assert_ne!(save::save_version_of(&b),Some(113));
        let o=save::world_from_bytes(&b).unwrap();assert!(!o.nether_lava_qa());levels(&o,3,false);
    }
    let mut w=world(Dimension::Infernal,true);spread(&mut w,240);levels(&w,7,true);
    let b=save::world_to_bytes(&w);assert_eq!(save::save_version_of(&b),Some(113));
    let mut o=save::world_from_bytes(&b).unwrap();assert!(o.nether_lava_qa());levels(&o,7,true);
    assert_eq!(o.chunk_count(),w.chunk_count());
    for c in w.chunks(){assert_eq!(o.chunk(c.pos).unwrap().blocks(),c.blocks());}
    let mut f=FluidSystem::new();
    for pos in o.chunk_positions(){f.notify_reopened_chunk_interior(&o,pos);}
    o.set_block_quiet(SOURCE,BlockId::AIR);f.notify(SOURCE);
    for _ in 0..600{f.tick(&mut o,0.05);}
    for i in 0..=8{assert!(o.get_block(SOURCE+IVec3::new(i,0,0)).is_air());}
    let b2=save::world_to_bytes(&o);assert_eq!(save::save_version_of(&b2),Some(113));
    let o2=save::world_from_bytes(&b2).unwrap();assert!(o2.nether_lava_qa());
    assert_eq!(o2.get_block(SOURCE),BlockId::AIR);
    let mut water=World::new(7);
    for x in -1..=17{for z in 0..=16{water.set_block_quiet(IVec3::new(x,99,z),STONE);}}
    water.set_block_quiet(SOURCE,WATER);spread(&mut water,240);
    for i in 1..=7{assert_eq!(water.get_block(SOURCE+IVec3::new(i,0,0)),block::fluid_block(FluidKind::Water,i as u8,false));}
    println!("LAVA_V113_SOLVER_OK legacy_dims=3 active=7 reopens=2 dry=1 water=7 marker=retained");
}
#[test]
fn qa_lava_v113_fail_closed_and_downgrade(){
    let mut w=world(Dimension::Infernal,true);spread(&mut w,240);
    let b=save::world_to_bytes(&w);let start=footer(&b);assert!(start+9+14*2<b.len());
    let bad=|v:Vec<u8>|assert!(save::game_from_bytes(&v).is_err());
    let mut v=b.clone();v[start+4]=Dimension::Overworld.id();bad(reseal(v));
    let mut v=b.clone();v[start+9+12..start+9+14].copy_from_slice(&982u16.to_le_bytes());bad(reseal(v));
    let mut v=b.clone();let row=v[start+9..start+23].to_vec();v[start+23..start+37].copy_from_slice(&row);bad(reseal(v));
    let mut v=b.clone();v[start+9..start+13].copy_from_slice(&i32::MAX.to_le_bytes());bad(reseal(v));
    let mut v=b.clone();v[start+5..start+9].copy_from_slice(&0u32.to_le_bytes());bad(reseal(v));
    let mut v=b.clone();let f=v.len()-16;v[f+4..f+8].copy_from_slice(&113u32.to_le_bytes());bad(reseal(v));
    let mut v=b.clone();v[start+12]^=1;bad(v);
    bad(b[..b.len()-1].to_vec());
    for d in Dimension::ALL{for raw in [941,974,975,981,982,65535]{
        let mut unmarked=World::new_dimension(7,d);unmarked.set_block_quiet(SOURCE,BlockId(raw));
        bad(save::world_to_bytes(&unmarked));
    }}
    let mut ambiguous=world(Dimension::Infernal,true);
    ambiguous.set_block_quiet(SOURCE+IVec3::new(0,1,0),block::LAVA_FLOWING);
    bad(save::world_to_bytes(&ambiguous));
    let path=std::env::temp_dir().join(format!("tc-qa-lava-v113-{}.dvxl",std::process::id()));
    let _=std::fs::remove_file(&path);
    save::save_world(&w,&path).unwrap();let before=std::fs::read(&path).unwrap();
    assert!(save::save_world(&World::new(7),&path).is_err());assert_eq!(std::fs::read(&path).unwrap(),before);
    assert!(save::save_world(&ambiguous,&path).is_err());assert_eq!(std::fs::read(&path).unwrap(),before);
    std::fs::remove_file(path).unwrap();
    println!("LAVA_V113_REJECT_OK footer=8 raw=18 ambiguous=1 downgrade=1 untouched=1");
}
#[test]
fn qa_lava_v113_inactive_dimension_and_exact_resave(){
    let surface=World::new(7);let mut net=world(Dimension::Infernal,true);spread(&mut net,240);
    let end=World::new_dimension(7,Dimension::Final);
    let empty_furnaces=HashMap::new();let empty_chests=HashMap::new();let empty_buttons=HashMap::new();
    let empty_enchanting=HashMap::new();let empty_anvils=HashMap::new();
    let e=save::SaveExtras{furnaces:&empty_furnaces,chests:&empty_chests,button_timers:&empty_buttons,
        enchanting:&empty_enchanting,anvils:&empty_anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let b=save::game_to_bytes_dimensions(7,&surface,None,&e,&[(&net,&e),(&end,&e)]);
    let g=save::game_from_bytes(&b).unwrap();assert_eq!(g.base_seed,7);assert!(!g.world.nether_lava_qa());
    let others:Vec<_>=g.others.iter().map(|d|(&d.world,&e)).collect();
    let n=&g.others.iter().find(|d|d.world.dimension==Dimension::Infernal).unwrap().world;
    assert!(n.nether_lava_qa());levels(n,7,true);
    let b2=save::game_to_bytes_dimensions(7,&g.world,None,&e,&others);assert_eq!(b,b2);
    println!("LAVA_V113_INACTIVE_OK exact=1 base_seed=7 dimension=1");
}
