use jogo_voxel::{
    block::{AIR,CHEST,STONE,WATER}, chunk::{Chunk,ChunkPos},
    dimension::Dimension, generation::generate_chunk, math::{IVec3,Vec3},
    save::{game_from_bytes,game_to_bytes_dimensions,load_game,save_game,save_version_of,
        version_backup_path,world_to_bytes,PlayerSave,SaveError,SaveExtras},
    storage::{chest_block,place_chest,world_chest_view,ChestFacing,ChestHalf,ChestJoinMode,ChestPose},
    survival::SurvivalState,world::World,
};
use std::{collections::HashMap,fs,path::PathBuf,time::{SystemTime,UNIX_EPOCH}};

fn river_world()->(World,IVec3) {
    let seed=10972397103727567392;
    let cp=ChunkPos::from_world(-3592,-753);
    let (x,z)=cp.origin();
    let mut w=World::new(seed);
    let mut chunk=generate_chunk(seed,cp);
    // Fixture de v22: mantém os blocos, mas não a origem das águas
    // subterrâneas nas bordas, um metadado que só existe a partir de v46.
    for x in 0..16 {
        for z in 0..16 {
            if x != 0 && x != 15 && z != 0 && z != 15 { continue; }
            for y in 0..128 {
                if chunk.get(x,y,z) == WATER {
                    chunk.set(x,y,z,AIR);
                    chunk.set(x,y,z,WATER);
                }
            }
        }
    }
    assert!((0..16).any(|x| (0..16).any(|z|
        (128..256).any(|y| chunk.river_surface_current(x,y,z) != 0))));
    w.insert_chunk(chunk);
    w.set_block_quiet(IVec3::new(x,254,z),STONE);
    (w,IVec3::new(x+1,254,z))
}

#[test]
fn sem_pose_editada_nao_promove_e_bau_antigo_permanece_em_v16() {
    let mut w=World::new(71);
    let a=IVec3::new(2,126,2);
    w.set_block_quiet(a,CHEST);
    let clean=world_to_bytes(&w);
    assert_eq!(save_version_of(&clean),Some(16));
    let mut c=Chunk::new(ChunkPos::new(8,8));
    c.set(3,126,3,chest_block(ChestPose{facing:ChestFacing::South,half:ChestHalf::Single}));
    assert!(!c.edited);
    w.insert_chunk(c);
    assert_eq!(world_to_bytes(&w),clean);
    let (mut river,_) = river_world();
    let v22=world_to_bytes(&river);
    assert_eq!(save_version_of(&v22),Some(22));
    river=game_from_bytes(&v22).unwrap().world;
    assert_eq!(world_to_bytes(&river),v22);
}

#[test]
fn v23_so_na_dimensao_inativa_roundtrip_e_v16_ao_retirar_ultima_pose() {
    let main=World::new(71);
    let a=IVec3::new(2,126,2);
    let mut inactive=World::new_dimension(71,Dimension::Infernal);
    inactive.set_block_quiet(a,CHEST);
    let e=SaveExtras{furnaces:Box::leak(Box::default()),chests:Box::leak(Box::default()),
        button_timers:Box::leak(Box::default()),enchanting:Box::leak(Box::default()),
        anvils:Box::leak(Box::default()),tech:None,village:None,endgame:None,structures:None,
        brewing:None,wither:None,beacons:None};
    let clean=game_to_bytes_dimensions(71,&main,None,&e,&[(&inactive,&e)]);
    inactive.set_block_quiet(a,chest_block(ChestPose{facing:ChestFacing::South,half:ChestHalf::Single}));
    let marked=game_to_bytes_dimensions(71,&main,None,&e,&[(&inactive,&e)]);
    assert_eq!(save_version_of(&marked),Some(23));
    let mut re=game_from_bytes(&marked).unwrap();
    assert_eq!(re.others[0].world.get_block(a),inactive.get_block(a));
    assert_eq!(game_to_bytes_dimensions(71,&re.world,None,&e,&[(&re.others[0].world,&e)]),marked);
    re.others[0].world.set_block_quiet(a,CHEST);
    assert_eq!(game_to_bytes_dimensions(71,&re.world,None,&e,&[(&re.others[0].world,&e)]),clean);
}

#[test]
fn v23_com_rio_backup_v22_estavel_e_v23_apos_retirar_poses() {
    let (mut w,p)=river_world();
    let other=p+IVec3::new(1,0,0);
    let temp=Scratch::new();
    let path=temp.0.join("mundo.sav");
    let at=Vec3::new(0.5,126.,0.5);
    let player=PlayerSave::new(at,0.,0.,at,SurvivalState::new());
    save_game(&w,&player,&HashMap::new(),&path).unwrap();
    let v22=fs::read(&path).unwrap();
    assert_eq!(save_version_of(&v22),Some(22));
    place_chest(&mut w,p,ChestFacing::North,ChestJoinMode::Auto).unwrap();
    place_chest(&mut w,other,ChestFacing::North,ChestJoinMode::Auto).unwrap();
    save_game(&w,&player,&HashMap::new(),&path).unwrap();
    let backed=version_backup_path(&path,22);
    let v23=fs::read(&path).unwrap();
    assert_eq!(save_version_of(&v23),Some(23));
    assert_eq!(fs::read(&backed).unwrap(),v22);
    let new=load_game(&path).unwrap();
    assert_eq!(world_chest_view(&new.world,p).unwrap().len(),54);
    let cp=w.chunk(jogo_voxel::chunk::ChunkPos::from_world(p.x,p.z)).unwrap().pos;
    let old_chunk=w.chunk(cp).unwrap();
    let new_chunk=new.world.chunk(cp).unwrap();
    for i in 0..16 { for j in 0..16 {
        for y in 114..256 {
            assert_eq!(new_chunk.river_surface_current(i,y,j),old_chunk.river_surface_current(i,y,j));
        }
    }}
    save_game(&new.world,new.player.as_ref().unwrap(),&new.furnaces,&path).unwrap();
    assert_eq!(fs::read(&path).unwrap(),v23);
    let backup23=version_backup_path(&path,23);
    assert!(!backup23.exists());
    w.set_block_quiet(p,AIR);w.set_block_quiet(other,AIR);
    save_game(&w,&player,&HashMap::new(),&path).unwrap();
    assert_eq!(fs::read(&path).unwrap(),v22);
    assert_eq!(fs::read(&backup23).unwrap(),v23);
    assert_eq!(fs::read(&backed).unwrap(),v22);
}

#[test]
fn v23_sem_pose_e_invalida_mesmo_com_crc_valido() {
    let (w,_) = river_world();
    let mut bytes=world_to_bytes(&w);
    assert_eq!(save_version_of(&bytes),Some(22));
    bytes[4..8].copy_from_slice(&23u32.to_le_bytes());
    bytes.truncate(bytes.len()-4);
    let crc=!bytes.iter().fold(!0u32,|mut crc,&byte|{
        crc^=u32::from(byte);
        for _ in 0..8 {crc=(crc>>1)^(0xEDB8_8320*(crc&1));}
        crc
    });
    bytes.extend_from_slice(&crc.to_le_bytes());
    assert!(matches!(game_from_bytes(&bytes),Err(SaveError::CorruptChunk)));
}

struct Scratch(PathBuf);
impl Scratch {
    fn new()->Self{
        let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let p=std::env::temp_dir().join(format!("tc-bau-versao-{}-{stamp}",std::process::id()));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
