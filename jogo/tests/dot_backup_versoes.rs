use jogo_voxel::{
    block::{CAMPFIRE_LIT,WATER}, campfire::{own_recipe,CampfireRecord,FoodSlot}, cod::CodRecord,
    horse::HorseRecord,item::{ItemRegistry,ItemStack,ITEM_COD,ITEM_SHIELD},math::{IVec3,Vec3},
    save::{game_from_bytes,save_game,save_version_of,version_backup_path,PlayerSave},
    survival::SurvivalState,world::World,
};
use std::{collections::HashMap,fs,path::PathBuf,time::{SystemTime,UNIX_EPOCH}};
struct Scratch(PathBuf);
impl Scratch { fn new() -> Self {
    let tag=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let p=std::env::temp_dir().join(format!("tc-version-backup-{}-{tag}",std::process::id()));
    fs::create_dir(&p).unwrap(); Self(p)
}}
impl Drop for Scratch {fn drop(&mut self){ let _=fs::remove_dir_all(&self.0); }}

fn player() -> PlayerSave {
    let pos=Vec3::new(8.5,81.0,8.5);
    PlayerSave::new(pos,0.0,0.0,pos,SurvivalState::new())
}
fn bump_player(p:&mut PlayerSave,r:&ItemRegistry) {
    p.survival.set_offhand(Some(ItemStack::new(r,ITEM_SHIELD,1)),r).unwrap();
}

#[test]
fn guarda_bytes_de_cada_versao_antes_de_gravar_18_19_20_21() {
    let tmp=Scratch::new();
    let path=tmp.0.join("mundo.dvxl");
    let mut w=World::new(9);
    let r=ItemRegistry::new();
    let mut p=player();
    let empty=HashMap::new();
    save_game(&w,&p,&empty,&path).unwrap();
    for (previous,next) in [(16,18),(18,19),(19,20),(20,21)] {
        let before=fs::read(&path).unwrap();
        assert_eq!(save_version_of(&before),Some(previous));
        match next {
            18=>bump_player(&mut p,&r),
            19=>assert!(w.set_horse_records(&[HorseRecord {
                id:11,pos:p.pos,yaw:0.0,temper:100,tamed:true,saddled:true,health:16., armor: None,
            }])),
            20=>{
                let cell=IVec3::new(9,81,8);
                w.set_block_quiet(cell,CAMPFIRE_LIT);
                assert!(w.set_campfire_records(&[CampfireRecord{pos:cell,slots:[
                    Some(FoodSlot{input:ItemStack::new(&r,ITEM_COD,1),recipe:own_recipe(ITEM_COD).unwrap(),elapsed:10}),
                    None,None,None,
                ]}],&r));
            }
            21=>{
                w.set_block_quiet(IVec3::new(10,81,8),WATER);
                assert!(w.set_cod_records(&[CodRecord{species:jogo_voxel::cod::FishSpecies::Cod,puff:jogo_voxel::pufferfish::PuffState::Small,tropical:None,id:1,pos:Vec3::new(10.5,81.2,8.5),yaw:0.0,health:3,name:None}]));
            }
            _=>unreachable!(),
        }
        save_game(&w,&p,&empty,&path).unwrap();
        let read=fs::read(version_backup_path(&path,previous)).unwrap();
        assert_eq!(read,before);
        assert!(game_from_bytes(&read).is_ok());
        assert_eq!(save_version_of(&fs::read(&path).unwrap()),Some(next));
    }
}

#[test]
fn salvar_mesmo_formato_nao_cria_copia_e_copia_util_nao_e_sobrescrita() {
    let tmp=Scratch::new();
    let path=tmp.0.join("mundo.dvxl");
    let w=World::new(9);
    let r=ItemRegistry::new();
    let mut p=player();
    let empty=HashMap::new();
    save_game(&w,&p,&empty,&path).unwrap();
    p.pos.x+=1.0;
    save_game(&w,&p,&empty,&path).unwrap();
    let backup=version_backup_path(&path,16);
    assert!(!backup.exists());
    let preserved=fs::read(&path).unwrap();
    bump_player(&mut p,&r);
    save_game(&w,&p,&empty,&path).unwrap();
    assert_eq!(fs::read(&backup).unwrap(),preserved);
    p.survival.set_offhand(None,&r).unwrap();
    p.pos.x+=2.0;
    save_game(&w,&p,&empty,&path).unwrap();
    let altered=fs::read(&path).unwrap();
    assert_ne!(preserved,altered);
    bump_player(&mut p,&r);
    save_game(&w,&p,&empty,&path).unwrap();
    assert_eq!(fs::read(&backup).unwrap(),preserved);
}

#[test]
fn backup_inacessivel_ou_corrompido_aborta_sem_tocar_save() {
    let tmp=Scratch::new();
    let path=tmp.0.join("mundo.dvxl");
    let w=World::new(9);
    let r=ItemRegistry::new();
    let mut p=player();
    let empty=HashMap::new();
    save_game(&w,&p,&empty,&path).unwrap();
    let before=fs::read(&path).unwrap();
    let backup=version_backup_path(&path,16);
    fs::create_dir(&backup).unwrap();
    bump_player(&mut p,&r);
    assert!(save_game(&w,&p,&empty,&path).is_err());
    assert_eq!(fs::read(&path).unwrap(),before);
    fs::remove_dir(&backup).unwrap();
    let mut corrupted=before.clone();
    let end=corrupted.len()-1;
    corrupted[end]^=1;
    fs::write(&backup,&corrupted).unwrap();
    assert!(save_game(&w,&p,&empty,&path).is_err());
    assert_eq!(fs::read(&path).unwrap(),before);
    assert_eq!(fs::read(&backup).unwrap(),corrupted);
    assert!(!path.with_extension("tmp").exists());
}
