use jogo_voxel::{
    block::GRASS, breeding::{self,COURTSHIP_TICKS}, dye_palette::DyeColor,
    farm_save::{decode,encode,FarmRecord,restore,snapshot},
    item::{ItemRegistry,ItemStack,ITEM_BOWL,ITEM_MUSHROOM_STEW,ITEM_BUCKET,ITEM_MILK_BUCKET,
        ITEM_SHEARS,ITEM_RED_MUSHROOM,ITEM_BROWN_MUSHROOM,ITEM_WHEAT,ITEM_STONE},
    math::{IVec3,Vec3}, milk::BucketUse, mob_model::{EntitySheet,MobModelParams,PartTex,live_mob_parts,part_faces},
    mobs::{Mob,MobKind}, mooshroom, save::{game_from_bytes,world_to_bytes,save_version_of},
    survival::{GameMode,SurvivalState}, texture, world::World,
};
const POS:Vec3=Vec3::new(8.5,81.,8.5);

#[test]
fn tigela_e_tesoura_adulto_transacional_com_inventario_cheio(){
    let reg=ItemRegistry::new();
    for (kind,mushroom) in [(MobKind::MooshroomRed,ITEM_RED_MUSHROOM),(MobKind::MooshroomBrown,ITEM_BROWN_MUSHROOM)]{
        let mut m=Mob::new(kind,POS,17);m.health=7.;
        let mut p=SurvivalState::new();
        p.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_BOWL,1));
        assert_eq!(mooshroom::stew(&m,&mut p,&reg),BucketUse::Applied);
        assert_eq!(p.inventory.held().unwrap().item,ITEM_MUSHROOM_STEW);
        assert_eq!(mooshroom::stew(&m,&mut p,&reg),BucketUse::Rejected);
        for slot in &mut p.inventory.slots{*slot=Some(ItemStack::new(&reg,ITEM_STONE,64));}
        p.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_BOWL,2));
        assert_eq!(mooshroom::stew(&m,&mut p,&reg),BucketUse::Drop(ItemStack::new(&reg,ITEM_MUSHROOM_STEW,1)));
        assert_eq!(p.inventory.held().unwrap().count,1);
        p.mode=GameMode::Creative;p.inventory.slots[1]=None;
        assert_eq!(mooshroom::stew(&m,&mut p,&reg),BucketUse::Applied);
        assert_eq!(mooshroom::stew(&m,&mut p,&reg),BucketUse::Applied);
        assert_eq!(p.inventory.held().unwrap().count,1);
        assert_eq!(p.inventory.count_item(ITEM_MUSHROOM_STEW),1);
        p.mode=GameMode::Survival;
        p.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_SHEARS,1));
        let prior=p.inventory.held().unwrap().durability.unwrap();
        let result=mooshroom::shear(&mut m,&mut p,&reg).unwrap();
        assert_eq!((result.item,result.count),(mushroom,5));
        assert_eq!(p.inventory.held().unwrap().durability,Some(prior-1));
        assert_eq!((m.kind,m.id,m.pos,m.health),(MobKind::Cow,17,POS,7.));
        assert!(mooshroom::shear(&mut m,&mut p,&reg).is_none());
        assert_eq!(p.inventory.held().unwrap().durability,Some(prior-1));
        p.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_BOWL,1));
        assert_eq!(mooshroom::stew(&m,&mut p,&reg),BucketUse::Rejected);
        p.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_BUCKET,1));
        assert_eq!(jogo_voxel::milk::collect(&mut p,&reg),BucketUse::Applied);
        assert_eq!(p.inventory.held().unwrap().item,ITEM_MILK_BUCKET);
        // Creative: conversão permanente, sem gastar a ferramenta.
        let mut creative_mob=Mob::new(kind,POS,19);
        p.mode=GameMode::Creative;
        let mut tool=ItemStack::new(&reg,ITEM_SHEARS,1);tool.durability=Some(1);
        p.inventory.slots[0]=Some(tool);
        assert_eq!(mooshroom::shear(&mut creative_mob,&mut p,&reg),Some(ItemStack::new(&reg,mushroom,5)));
        assert_eq!(creative_mob.kind,MobKind::Cow);assert_eq!(p.inventory.held().unwrap().durability,Some(1));
        assert!(mooshroom::shear(&mut creative_mob,&mut p,&reg).is_none());
    }
    println!("MOOSHROOM_INTERACTIONS_OK variants=2 filled_slot=2 full_drop=2 creative=2 creative_shear=2 converted=2 mushrooms_each=5 no_repeat=1");
}

fn row(id:u64,kind:MobKind,color:DyeColor)->FarmRecord{
    FarmRecord{id,kind,pos:POS,yaw:0.,health:8.,juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:color,egg_seconds_left:None, extra:None,}
}

#[test]
fn far4_v66_condicional_com_lã_colorida_e_legado(){
    let rows=[row(1,MobKind::MooshroomRed,DyeColor::White),row(2,MobKind::MooshroomBrown,DyeColor::White),row(3,MobKind::Sheep,DyeColor::Blue)];
    let mut w=World::new(66);
    let old=world_to_bytes(&w);
    let data=encode(&rows).unwrap();
    assert_eq!(&data[..4],b"FAR4");assert_eq!(data.len(),6+3*33);
    assert_eq!(decode(&data).unwrap().0,rows);
    let mut no_variant=data.clone();no_variant[..4].copy_from_slice(b"FAR3");
    assert!(decode(&no_variant).is_err());
    w.set_farm_records(&rows).unwrap();
    let bytes=world_to_bytes(&w);assert_eq!(save_version_of(&bytes),Some(66));
    let n=bytes.len();assert_eq!(&bytes[n-8..n-4],b"MCF4");assert_eq!(u32::from_le_bytes(bytes[n-12..n-8].try_into().unwrap()),58);
    assert_eq!(&bytes[n-16..n-12],b"SCF3");
    let mut reopened=game_from_bytes(&bytes).unwrap().world;
    assert_eq!(reopened.farm_records(),rows);assert_eq!(world_to_bytes(&reopened),bytes);
    let mut bad=bytes.clone();bad.drain(n-12..n-4);bad[4..8].copy_from_slice(&58u32.to_le_bytes());
    let end=bad.len()-4;let crc=jogo_voxel::texpack::crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);
    assert!(game_from_bytes(&bad).is_err());
    reopened.set_farm_records(&rows[..2]).unwrap();
    let only=world_to_bytes(&reopened);let n=only.len();assert_eq!(save_version_of(&only),Some(66));
    assert_ne!(u32::from_le_bytes(only[n-12..n-8].try_into().unwrap()),58);
    reopened.set_farm_records(&rows[2..]).unwrap();assert_eq!(save_version_of(&world_to_bytes(&reopened)),Some(58));
    reopened.set_farm_records(&[]).unwrap();assert_eq!(world_to_bytes(&reopened),old);
    println!("MOOSHROOM_SAVE_OK v66=1 mixed_v58=1 row_bytes=33 variants=2 malformed=2 legacy=1");
}

#[test]
fn trigo_coguvacas_cruzam_entre_si_nao_com_vaca_e_cria_sem_colheita(){
    let reg=ItemRegistry::new();let mut p=SurvivalState::new();
    let mut w=World::new(66);w.set_block_quiet(IVec3::new(8,80,8),GRASS);
    let mut cows=vec![Mob::new(MobKind::MooshroomRed,POS,1),Mob::new(MobKind::Cow,POS,3)];
    for m in &mut cows{assert!(breeding::feed(m,ITEM_WHEAT,0));}
    assert_eq!(breeding::tick(&mut cows,&w,COURTSHIP_TICKS),0);
    let mut pair=vec![Mob::new(MobKind::MooshroomRed,POS,5),Mob::new(MobKind::MooshroomBrown,POS,7)];
    for m in &mut pair{assert!(breeding::feed(m,ITEM_WHEAT,0));}
    assert_eq!(breeding::tick(&mut pair,&w,COURTSHIP_TICKS),1);
    let baby=&mut pair[2];assert!(baby.is_juvenile());assert!(baby.kind.is_mooshroom());
    assert_eq!(baby.death_loot_all(&reg),(Vec::new(),0));
    p.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_BOWL,1));
    assert_eq!(mooshroom::stew(baby,&mut p,&reg),BucketUse::Rejected);
    p.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_SHEARS,1));assert!(mooshroom::shear(baby,&mut p,&reg).is_none());
    let records=snapshot(&pair,COURTSHIP_TICKS);let mut restored=Vec::new();restore(&mut restored,&records,0);
    assert!(restored.iter().any(|m|m.is_juvenile()&&m.kind.is_mooshroom()));
    println!("MOOSHROOM_BREED_QA_OK parents=2 baby=1 cross_cow=0 juvenile_harvest=0 restored=1");
}

#[test]
fn modelo_folha_distinta_e_tres_plantas_duas_faces(){
    for (kind,sheet,tile) in [(MobKind::MooshroomRed,EntitySheet::MooshroomRed,texture::TILE_RED_MUSHROOM),
        (MobKind::MooshroomBrown,EntitySheet::MooshroomBrown,texture::TILE_BROWN_MUSHROOM)]{
        let m=Mob::new(kind,POS,1);let parts=live_mob_parts(&m,&MobModelParams::idle());
        let crosses:Vec<_>=parts.iter().filter(|p|matches!(p.tex,PartTex::CrossPlant{..})).collect();
        assert_eq!(crosses.len(),3);
        for p in crosses{for (i,f) in part_faces(p).into_iter().enumerate(){
            assert_eq!(f.tile,tile);
            let winding=(f.corners[1]-f.corners[0]).cross(f.corners[2]-f.corners[0]);
            if i<4{assert!(winding.length()>0.);assert!(winding.normalized().dot(f.normal)>0.99);}
            else{assert_eq!(winding.length(),0.);}
        }}
        assert!(parts.iter().filter_map(|p|if let PartTex::Sheet{sheet:s,..}=p.tex{Some(s)}else{None}).all(|s|s==sheet));
    }
    assert_ne!(EntitySheet::MooshroomRed.layer(),EntitySheet::MooshroomBrown.layer());
    println!("MOOSHROOM_MODEL_OK sheets=2 mushrooms_each=3 cross_planes=2 doubled=1");
}
