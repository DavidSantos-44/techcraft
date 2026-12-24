#![cfg(all(feature="experimental-kelp-core",not(feature="render")))]
use jogo_voxel::{block::{self,FluidKind,STONE,WATER,WATER_FALLING},crafting::{self,CraftingGrid},
    eating::EatingUse,furnace::{FurnaceKind,FurnaceState},item::{ItemRegistry,ItemStack,ITEM_COAL,ITEM_KELP,
    ITEM_DRIED_KELP,ITEM_DRIED_KELP_BLOCK},kelp_core::{KelpActionReject,KelpWaterQa,PlacementReject,State},
    math::IVec3,save,survival::{GameMode,SurvivalState}};
fn p(x:i32,y:i32,z:i32)->IVec3{IVec3::new(x,y,z)}
fn reseal(mut b:Vec<u8>)->Vec<u8>{let end=b.len()-4;let crc=jogo_voxel::texpack::crc32(&b[..end]);b[end..].copy_from_slice(&crc.to_le_bytes());b}

#[test]
fn kelp_checkpoint_harvest_smoke_eat_compact_real_qa(){
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir=std::env::temp_dir().join(format!("tc-kelp-klp1-{}-{nonce}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let recipes=dir.join("data/minecraft/recipe");std::fs::create_dir_all(&recipes).unwrap();
    std::fs::write(recipes.join("smoker.json"),br#"{"type":"minecraft:smoking","ingredient":{"item":"minecraft:kelp"},"result":{"id":"minecraft:dried_kelp"},"cookingtime":100,"experience":0.5}"#).unwrap();
    // The existing data loader requires a usable general recipe piece.
    // Actual Java packs contain both kelp recipes; this synthetic source
    // includes furnace and smoker with deliberately distinct XP.
    std::fs::write(recipes.join("furnace.json"),br#"{"type":"minecraft:smelting","ingredient":{"item":"minecraft:kelp"},"result":{"id":"minecraft:dried_kelp"},"cookingtime":200,"experience":0.25}"#).unwrap();
    std::env::set_var("DADOS_MINECRAFT",&dir);
    let data=jogo_voxel::vanilla_data::global().expect("synthetic local recipe");
    assert_eq!(data.kelp_smoking.unwrap().xp,0.5);
    assert_eq!(data.smelt_recipe(ITEM_KELP).unwrap().xp,0.25);
    const SEED:u64=231007;let items=ItemRegistry::new();
    let staple=ItemStack::new(&items,ITEM_KELP,1);
    let mut q=KelpWaterQa::new(SEED);let mut player=SurvivalState::new();
    let horizontal=block::fluid_block(FluidKind::Water,3,false);
    let base=p(8,150,8);q.fixture_set(p(8,149,8),STONE);
    q.fixture_set(base,WATER_FALLING);
    for dy in 1..=10{
        q.fixture_set(p(8,150+dy,8),match dy%3{0=>WATER,1=>horizontal,_=>WATER_FALLING});
    }
    player.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_KELP,0));
    assert_eq!(q.place_selected(base,0,&mut player.inventory,GameMode::Survival,&items),Err(KelpActionReject::InvalidStack));
    assert_eq!(q.plant(base),None);
    player.inventory.slots[0]=Some(staple);
    assert_eq!(q.place_selected(p(4000,150,4000),0,&mut player.inventory,GameMode::Survival,&items),
        Err(KelpActionReject::Place(PlacementReject::Cold)));
    assert_eq!(player.inventory.held(),Some(staple));
    assert_eq!(q.place_selected(base,0,&mut player.inventory,GameMode::Survival,&items),Ok(State::Head(0)));
    assert!(player.inventory.held().is_none());
    assert_eq!(q.place_selected(base,0,&mut player.inventory,GameMode::Survival,&items),Err(KelpActionReject::Held));
    for dy in 0..10{
        assert!(q.grow(p(8,150+dy,8),0.14).is_none());
        assert!(q.grow(p(8,150+dy,8),0.0).is_some());
        assert_eq!(q.fixture_block(p(8,151+dy,8)),Some(WATER));
        assert_eq!(q.plant(p(8,150+dy,8)),Some(State::Body));
    }
    assert_eq!(q.plant(p(8,160,8)),Some(State::Head(10)));
    // The existing source/provenance controls are inside the same World.
    let control=p(9,150,8);q.fixture_set(p(9,149,8),STONE);q.fixture_set(control,horizontal);
    let creative=p(10,150,8);q.fixture_set(p(10,149,8),STONE);q.fixture_set(creative,WATER);
    player.inventory.slots[0]=Some(staple);
    assert_eq!(q.place_selected(control,4,&mut player.inventory,GameMode::Creative,&items),
        Err(KelpActionReject::Place(PlacementReject::Water)));
    assert_eq!(q.place_selected(creative,4,&mut player.inventory,GameMode::Creative,&items),Ok(State::Head(4)));
    assert_eq!(player.inventory.held(),Some(staple));
    assert!(q.harvest_drops(creative,0,GameMode::Creative,&items).unwrap().is_empty());
    assert!(q.harvest_drops(creative,0,GameMode::Creative,&items).is_none());
    assert_eq!(q.fixture_block(control),Some(horizontal));

    let checkpoint=q.checkpoint().unwrap();
    assert_eq!(&checkpoint[..4],b"KLP1");assert!(save::game_from_bytes(&checkpoint).is_err());
    let base_len=u32::from_le_bytes(checkpoint[6..10].try_into().unwrap())as usize;
    let rows=14+base_len;
    assert_eq!(save::save_version_of(&checkpoint[14..rows]),Some(save::SAVE_VERSION));
    let native=save::world_from_bytes(&checkpoint[14..rows]).unwrap();
    assert_eq!(native.get_block(base),WATER);assert_eq!(native.get_block(control),horizontal);
    assert!(State::from_wire(27).is_none());
    // Reject malformed archive before returning a world: wrong seed,
    // outer CRC, unknown magic/version, duplicate/unsorted cells, cold
    // coordinate, invalid semantic state, invalid chain, truncated/base claim.
    assert!(KelpWaterQa::reopen_checkpoint(&checkpoint,SEED+1).is_err());
    let mut bad=checkpoint.clone();bad[0]^=1;assert!(KelpWaterQa::reopen_checkpoint(&bad,SEED).is_err());
    let mut bad=checkpoint.clone();bad[4]=2;assert!(KelpWaterQa::reopen_checkpoint(&reseal(bad),SEED).is_err());
    let mut bad=checkpoint.clone();bad[rows+2]^=1;assert!(KelpWaterQa::reopen_checkpoint(&bad,SEED).is_err());
    let mut bad=checkpoint.clone();let first=bad[rows..rows+13].to_vec();bad[rows+13..rows+26].copy_from_slice(&first);
    assert!(KelpWaterQa::reopen_checkpoint(&reseal(bad),SEED).is_err());
    let mut bad=checkpoint.clone();bad[rows..rows+4].copy_from_slice(&10000i32.to_le_bytes());
    assert!(KelpWaterQa::reopen_checkpoint(&reseal(bad),SEED).is_err());
    let mut bad=checkpoint.clone();bad[rows+12]=27;
    assert!(KelpWaterQa::reopen_checkpoint(&reseal(bad),SEED).is_err());
    let mut bad=checkpoint.clone();bad[rows+12]=0;
    assert!(KelpWaterQa::reopen_checkpoint(&reseal(bad),SEED).is_err());
    let mut bad=checkpoint.clone();bad[14]^=1;
    assert!(KelpWaterQa::reopen_checkpoint(&reseal(bad),SEED).is_err());
    assert!(KelpWaterQa::reopen_checkpoint(&checkpoint[..checkpoint.len()-1],SEED).is_err());
    let mut bad=checkpoint.clone();bad[10..14].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(KelpWaterQa::reopen_checkpoint(&reseal(bad),SEED).is_err());
    // Unknown raw world IDs are refused on both writer and reader,
    // even with valid native/outer CRCs and no plants. This is a generic
    // invalid sentinel, not an allocation for kelp or another front.
    let invalid=block::BlockId(u16::MAX);
    let mut wrong=KelpWaterQa::new(SEED);wrong.fixture_set(base,invalid);
    assert!(wrong.checkpoint().is_err());
    let mut raw=jogo_voxel::world::World::new(SEED);raw.set_block_quiet(base,invalid);
    let raw_bytes=save::world_to_bytes(&raw);
    let mut forged=b"KLP1".to_vec();forged.extend_from_slice(&1u16.to_le_bytes());
    forged.extend_from_slice(&(raw_bytes.len()as u32).to_le_bytes());
    forged.extend_from_slice(&0u32.to_le_bytes());forged.extend_from_slice(&raw_bytes);
    forged.extend_from_slice(&jogo_voxel::texpack::crc32(&forged).to_le_bytes());
    assert!(KelpWaterQa::reopen_checkpoint(&forged,SEED).is_err());
    let wrap_base=|base:&[u8]|{
        let mut b=b"KLP1".to_vec();b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&(base.len()as u32).to_le_bytes());b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(base);b.extend_from_slice(&jogo_voxel::texpack::crc32(&b).to_le_bytes());b
    };
    let mut oversized=save::world_to_bytes(&jogo_voxel::world::World::new(SEED));
    oversized[17..21].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(KelpWaterQa::reopen_checkpoint(&wrap_base(&reseal(oversized)),SEED).is_err());
    let pos=jogo_voxel::math::Vec3::new(8.5,150.,8.5);
    let hidden=save::PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
    let normal_world=jogo_voxel::world::World::new(SEED);
    let with_player=save::game_to_bytes(&normal_world,Some(&hidden),&std::collections::HashMap::new());
    assert!(KelpWaterQa::reopen_checkpoint(&wrap_base(&with_player),SEED).is_err());

    let path=dir.join("checkpoint.klp1");std::fs::write(&path,&checkpoint).unwrap();
    let mut back=KelpWaterQa::reopen_checkpoint(&std::fs::read(&path).unwrap(),SEED).unwrap();
    assert_eq!(back.checkpoint().unwrap(),checkpoint);
    assert_eq!(back.plant(p(8,160,8)),Some(State::Head(10)));
    // Harvest from second segment after actual reopen, no double drop.
    let harvest=back.harvest_drops(p(8,151,8),6,GameMode::Survival,&items).unwrap();
    assert_eq!(harvest.len(),1);assert_eq!(harvest[0].stack,ItemStack::new(&items,ITEM_KELP,10));
    assert!(back.harvest_drops(p(8,151,8),6,GameMode::Survival,&items).is_none());
    assert_eq!(back.plant(base),Some(State::Head(6)));
    for dy in 1..=10{let pos=p(8,150+dy,8);assert_eq!(back.plant(pos),None);assert_eq!(back.fixture_block(pos),Some(WATER));}
    assert_eq!(back.fixture_block(control),Some(horizontal));
    let after=back.checkpoint().unwrap();assert_ne!(after,checkpoint);
    std::fs::write(dir.join("after.klp1"),&after).unwrap();
    let reopened=KelpWaterQa::reopen_checkpoint(&std::fs::read(dir.join("after.klp1")).unwrap(),SEED).unwrap();
    assert_eq!(reopened.checkpoint().unwrap(),after);
    assert_eq!(reopened.plant(base),Some(State::Head(6)));
    assert_eq!(std::fs::read(&path).unwrap(),checkpoint);
    // The real drop stack survives full inventory; after a free slot it
    // moves exactly once, then the actual smoker shift-click/tick eats it.
    player.inventory.slots.fill(Some(ItemStack::new(&items,jogo_voxel::item::ITEM_STONE,64)));
    let remainder=player.inventory.add(harvest[0].stack,&items).expect("full inventory keeps drop");
    assert_eq!(remainder,harvest[0].stack);
    player.inventory.slots[0]=None;
    assert!(player.inventory.add(remainder,&items).is_none());
    assert_eq!(player.inventory.count_item(ITEM_KELP),10);
    player.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_COAL,2)); // smoker acelera queima; um carvão rende oito operações
    let mut smoker=FurnaceState::new();
    assert!(smoker.quick_move_from_inventory(FurnaceKind::Smoker,&mut player.inventory,0,&items));
    assert!(smoker.quick_move_from_inventory(FurnaceKind::Smoker,&mut player.inventory,1,&items));
    assert_eq!(player.inventory.count_item(ITEM_KELP),0);
    assert_eq!(smoker.tick_for(FurnaceKind::Smoker,4.95,&items),0);
    assert_eq!(smoker.tick_for(FurnaceKind::Smoker,0.05,&items),1);
    assert_eq!(smoker.tick_for(FurnaceKind::Smoker,45.,&items),9);
    assert!(smoker.input.is_none()&&smoker.fuel.is_none());assert_eq!(smoker.xp_pending,5.);
    assert!(player.inventory.add(smoker.output.take().unwrap(),&items).is_none());
    assert_eq!(player.inventory.count_item(ITEM_DRIED_KELP),10);
    player.inventory.set_selected(0);player.hunger=18.;player.saturation=0.;
    let mut eat=EatingUse::default();assert!(eat.begin(&player,&items));
    for _ in 0..15{assert!(eat.advance(0.05,true,&mut player,&items).is_none());}
    assert_eq!(player.hunger,18.);assert!(eat.advance(0.05,true,&mut player,&items).is_some());
    assert_eq!(player.hunger,19.);assert!((player.saturation-0.6).abs()<1e-6);
    assert_eq!(player.inventory.count_item(ITEM_DRIED_KELP),9);
    let mut grid=CraftingGrid::new(3,3);assert!(player.inventory.remove_plain_item(ITEM_DRIED_KELP,9));
    grid.cells.fill(Some(ItemStack::new(&items,ITEM_DRIED_KELP,1)));
    let result=grid.craft_once(&crafting::recipes(),&items).unwrap();
    assert_eq!(result,ItemStack::new(&items,ITEM_DRIED_KELP_BLOCK,1));
    assert!(grid.cells.iter().all(Option::is_none));assert!(player.inventory.add(result,&items).is_none());
    assert_eq!(player.inventory.count_item(ITEM_DRIED_KELP_BLOCK),1);
    assert_eq!(player.inventory.count_item(ITEM_DRIED_KELP),0);
    std::env::remove_var("DADOS_MINECRAFT");std::fs::remove_dir_all(dir).unwrap();
    println!("KELP_KLP1_PIPELINE_OK placement_debit=1 creative_no_debit=1 grow=10 archive_reopens=2 malformed=15 water_sources=11 raw_drop=10 full_inventory=1 smoked=10 eat_ticks=16 compact=9 source_unchanged=1 native_ids=0 fixture_xp=1");
}
