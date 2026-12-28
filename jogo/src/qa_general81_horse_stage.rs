//! Author-only fixture: an ordinary HOR + HLF1 world in a NEW directory.
//! This module is excluded from the release feature graph. No runtime marker,
//! capability, special save writer, App mutation or personal save access.
use crate::{
    block::{AIR,GRASS,OAK_FENCE},chunk::ChunkPos,
    horse::{HorseArmor,HorseRecord},
    horse_breeding::{Archive,Attributes,Life,Phenotype,Record},
    item::{ItemName,ItemRegistry,ItemStack,ITEM_SADDLE,ITEM_GOLDEN_HORSE_ARMOR},
    math::{IVec3,Vec3},native_world_clock::{self,Clock},physics::Player,
    save::{self,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::Path};

pub const NAME:&str="Cavalos - sela e equipamentos";
pub const SEED:u64=207;
pub const EMPTY_HORSE:u32=901;
pub const EQUIPPED_HORSE:u32=903;
const P:Vec3=Vec3::new(5.5,250.,5.5);
const Q:Vec3=Vec3::new(11.5,250.,5.5);

pub fn prepare(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("informe pasta absoluta nova".into());}
    // Never open, overwrite, clean up, or follow an existing destination.
    std::fs::create_dir(root).map_err(|e|e.to_string())?;
    let cp=ChunkPos::new(0,0);
    let mut world=World::new(SEED);
    // Same authored elevation and generated backing area as the exact
    // ordinary saddle and Shift source proofs. Clear the paddock only.
    world.generate_area(cp,2);
    for x in 0..16{for z in 0..16{for y in 245..256{
        let fence=y==250&&(x==0||x==15||z==0||z==15||(x==8&&z<=10));
        world.set_block_quiet(IVec3::new(x,y,z),if y==249{GRASS}else if fence{OAK_FENCE}else{AIR});
    }}}
    world.relight_area(cp);
    // Two accessible pens, joined by a walkway at z=11..14. The
    // initial player's ray is clear of fences and targets horse 901.
    let horses=[
        HorseRecord{id:EMPTY_HORSE,pos:P,yaw:0.,temper:100,tamed:true,saddled:false,health:24.,armor:None},
        HorseRecord{id:EQUIPPED_HORSE,pos:Q,yaw:0.,temper:100,tamed:true,saddled:true,health:24.,armor:Some(HorseArmor::Gold)},
    ];
    let native=Archive{records:horses.iter().map(|h|Record{id:h.id,life:Life::default(),
        phenotype:Phenotype{color:4,markings:2},
        attributes:Attributes{health:24.,jump_strength:0.65,movement_speed:0.18}}).collect(),phase:0.};
    if !world.set_horse_records(&horses)||!world.set_horse_life_archive(Some(native.clone())){
        return Err("HOR/HLF1 inválidos".into());
    }
    let clock=Clock::from_parts(6000,0,0,true).map_err(|_|"relógio nativo inválido")?;
    if !native_world_clock::prepare_ordinary_preview(&mut world,clock){return Err("relógio não instalado".into());}
    let reg=ItemRegistry::new();
    let mut survival=SurvivalState::new();survival.mode=GameMode::Survival;
    let saddle=ItemStack::new(&reg,ITEM_SADDLE,1);
    let armor=ItemStack::new(&reg,ITEM_GOLDEN_HORSE_ARMOR,1);
    survival.inventory.slots[0]=Some(saddle);
    survival.inventory.slots[1]=Some(saddle);
    survival.inventory.slots[2]=Some(ItemStack{name:ItemName::new("Sela com nome"),..saddle});
    survival.inventory.slots[3]=Some(ItemStack{name:ItemName::new("Armadura com nome"),..armor});
    survival.inventory.set_selected(0);
    let feet=P+Vec3::new(0.,0.,2.5);
    let d=P+Vec3::new(0.,0.8,0.)-Player::new(feet).eye();
    let player=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,survival);
    let entry=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    assert_eq!(entry.slug,crate::shell::sanitize_world_name(NAME));
    // Normal writer only. The scene has no special per-world/root marker.
    save::save_game(&world,&player,&HashMap::new(),&entry.save_path).map_err(|e|e.to_string())?;
    let bytes=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(save::save_version_of(&bytes),Some(u32::from_le_bytes(*b"HLF1")));
    let cold=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(cold.world.horse_records(),horses.as_slice());
    assert_eq!(cold.world.horse_life_archive(),Some(&native));
    assert_eq!(cold.world.dimension,crate::dimension::Dimension::Overworld);
    assert_eq!(native_world_clock::archived(&cold.world),Some(clock));
    let slots=cold.player.ok_or("jogador ausente")?.survival.inventory.slots;
    assert_eq!(slots[0],Some(saddle));assert_eq!(slots[1],Some(saddle));
    assert_eq!(slots[2].unwrap().name,ItemName::new("Sela com nome"));
    assert_eq!(slots[3].unwrap().name,ItemName::new("Armadura com nome"));
    assert!(entry.dir.read_dir().map_err(|e|e.to_string())?.all(|r|r.is_ok_and(|e|{
        e.file_name().to_str().is_some_and(|n|!n.starts_with("qa-")&&!n.ends_with("-cena.cfg"))
    })));
    // No debug mechanics, fabricated occupation, post-interaction witness,
    // or marker is shipped. Root guide explains actual ordinary actions.
    let guide="CAVALOS — SELA E EQUIPAMENTOS\nVocê começa no lado do cavalo domesticado sem sela. Clique direito nele com a sela comum (slot 1). Outra tentativa não deve gastar uma segunda sela. O slot 3 possui uma sela nomeada para teste de recusa sem perder esse item.\nO segundo cavalo (outro lado, passagem ao sul) já tem sela e armadura de ouro. Ctrl + botão direito abre equipamentos. Shift + clique para remover/colocar. Repetir em slot vazio não deve criar itens. A armadura nomeada no slot 4 também não pode perder o nome. Salve e reabra.\nEste curral é um mundo comum preparado antes dos testes, sem escopo assinado. Não usa os seus mundos.\n";
    std::fs::write(root.join("CAVALOS-NOVO-TESTE.txt"),guide).map_err(|e|e.to_string())?;
    println!("G81_ORDINARY_HORSE_STAGE_OK ordinary_save=1 native_HLF1=2 authored_bodies=2 preinteraction=1 no_markers=1");
    Ok(())
}
