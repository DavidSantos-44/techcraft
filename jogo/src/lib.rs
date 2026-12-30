//! Núcleo do jogo voxel do David (fundação + streaming/iluminação/HUD + subsolo/luz/texturas).
//!
//! Tudo aqui é offline, singleplayer e sem dependências externas: mundo,
//! blocos, geração, meshing, física/colisão, raycast e salvamento.
//! A janela/GPU (`render`, feature opcional) é só uma casca sobre este núcleo.

#[cfg(feature="qa-camaras")]
pub mod camara_desafio;
#[cfg(feature="qa-camaras")]
pub mod omen_qa;
#[cfg(feature="qa-omen-app")]
pub mod omen_stage_qa;
#[cfg(feature="qa-cidade-ancestral")]
pub mod cidade_ancestral;
pub mod alchemy;
pub mod damage_window;
pub mod instant_pending;
pub mod magic_combat_qa;
pub mod witch;
pub mod slime;
pub mod husk;
#[cfg(feature="qa-golem-repair")] pub mod golem_repair;
#[cfg(feature="qa-golem-creation-plan")] pub mod golem_creation_plan;
#[cfg(feature="qa-golem-creation-native")] pub mod golem_creation_native_qa;
pub mod cave_spider;
pub mod tipped_arrow;
pub mod lingering;
pub mod ambience;
pub mod anim;
pub mod audio;
pub mod advancement;
pub mod advancement_qa;
pub mod advancement_view;
pub mod swim_audio;
pub mod beacon;
#[cfg(feature="experimental-beacon-parity")]
pub mod beacon_session;
#[cfg(feature="experimental-beacon-overlap")]
pub mod beacon_overlap;
#[cfg(feature="experimental-hidden-effects")]
pub mod hidden_effects;
pub mod biome;
pub mod block;
pub mod building;
pub mod breeding;
pub mod boat;
mod vehicle;
pub mod minecart;
pub mod mineshaft;
pub mod bastiao;
pub mod monumento;
pub mod estruturas_menores;
pub mod mansao;
pub mod estruturas_restantes;
pub mod mobs_novos;
pub mod jardim_palido;
pub mod arqueologia;
pub mod mobs_restantes;
pub mod ferraria;
pub mod fortalezas;
pub mod vela_corda;
pub mod tartaruga;
pub mod golfinho;
pub mod cobre;
pub mod betula;
pub mod raposa;
pub mod urso;
pub mod panda;
pub mod fauna_infernal;
pub mod cerco;
pub mod condutor;
pub mod cod;
pub mod pufferfish;
pub mod tropical_fish;
pub mod squid;
pub mod sign;
pub mod cat_spawn;
pub mod cat_village;
pub mod cat_qa;
pub mod wolf;
pub mod wolf_variant;
pub mod armadillo;
#[cfg(feature="qa-armadillo-natural-site")] pub mod armadillo_natural;
#[cfg(feature="qa-armadillo-scute-clock")] pub mod armadillo_scute;
#[cfg(feature = "qa-cat-arena")]
pub mod cat_arena;
pub mod horse;
#[cfg(feature="qa-donkey-natural-site")] pub(crate) mod donkey_natural;
#[cfg(feature="qa-equine-cargo-core")] pub mod equine_cargo;
#[cfg(feature="qa-horse-breeding-core")] pub mod horse_breeding;
pub mod cake;
pub mod campfire;
pub mod chunk;
pub mod crafting;
pub mod compass;
pub mod diag;
pub mod launch_root;
#[cfg(feature="qa-regional-clock-prototype")]
pub mod regional_clock_qa;
pub mod digital;
pub mod dimension;
pub mod ecossistema;
pub mod endgame;
#[cfg(feature="qa-end-outer-archipelago")]
pub mod end_outer_archipelago_qa;
#[cfg(feature="qa-end-city-region-catalog")]
pub mod end_city_region_qa;
#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
mod end_city_layout_qa;
#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
mod end_island_java_qa;
#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
mod end_blended_java_qa;
#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
mod end_city_java_position_qa;
#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
mod end_gateway_java_qa;
#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-small-islands"))]
mod end_decoration_random_qa;
#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-small-islands"))]
mod end_small_islands_java_qa;
#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-chorus-runtime"))]
mod end_chorus_java_qa;
#[cfg(feature="qa-pearl-kinematics")]
pub mod pearl_kinematics;
#[cfg(feature="qa-pearl-ordinary-core")]
pub mod pearl_ordinary_core;
mod projectile_archive;
pub mod end_city;
pub mod end_city_scene;
pub mod drops;
pub mod enchant;
pub mod experience;
pub mod farming;
pub mod cocoa;
pub mod sweet_berry;
pub mod cave_vine;
pub mod cavernas;
pub mod farm_save;
pub mod fishing;
pub mod flight;
pub mod fluid;
pub mod furnace;
pub mod generation;
pub mod geography;
pub mod hud;
pub mod icones;
pub mod item;
pub mod item_frame;
pub mod painting;
pub mod jobs;
pub mod keys;
pub mod kinetic;
pub mod light;
pub mod math;
pub mod nausea_view;
pub mod meshing;
#[cfg(feature = "qa-mesh-sections")]
pub mod mesh_publication_probe;
#[cfg(feature = "experimental-mesh-sections-app")]
pub mod mesh_ab_scene;
pub mod mob_model;
pub mod mobs;
#[cfg(feature="qa-bat-native")] pub mod bat_native;
#[cfg(feature="qa-endermite-native")] pub mod endermite_native;
#[cfg(feature="qa-endermite-ordinary")] pub(crate) mod endermite_ordinary;
pub mod occlusion;
pub mod perf;
pub mod physics;
pub mod pumpkin;
pub mod raycast;
pub mod redstone;
pub mod observer;
pub mod dispenser;
pub mod save;
pub mod shaders;
pub mod shell;
pub mod sky;
pub mod shearing;
pub mod soundpack;
pub mod music_stream;
pub mod storage;
pub mod structures;
pub mod streaming;
pub mod phantom_arena;
pub mod phantom_attempt;
pub mod phantom_flight;
pub mod phantom_rest;
pub mod survival;
pub mod slow_fall;
pub mod shulker;
pub mod shulker_box;
pub mod ship_treasure;
pub mod shield;
pub mod tech;
pub mod updater;
pub mod texture;
pub mod texpack;
pub mod vanilla_data;
pub mod jukebox;
#[cfg(feature="experimental-jukebox")]
pub mod jukebox_text;
pub mod jukebox_archive;
pub mod viewmodel;
pub mod vanilla_loot;
pub mod vanilla_model;
pub mod vanilla_structure;
pub mod village;
pub mod merchant;
pub mod village_restock;
pub mod village_claims;
pub mod village_nav;
pub mod villager_farm;
pub mod villager_breed;
pub mod weather;
pub mod wither;
pub mod world;

#[cfg(feature = "render")]
pub mod render;

pub mod milk;
pub mod mooshroom;
#[cfg(feature="qa-mooshroom-stew-core")]
pub(crate) mod mooshroom_stew_native;

pub mod eggs;
pub mod bow;
pub mod breath;
pub mod eating;
pub mod bucket;

pub mod falling_blocks;

pub mod pressure_plate;

#[cfg(feature = "experimental-natural-springs")]
pub mod spring_pilot;

pub mod dye_palette;
pub mod bee;

pub mod hive_bundle;

// Física QA de bloco de mel.
pub mod honey;
// Provas de corrente seca por eixos, sem estado artificial.
pub mod chain;
pub mod oak_strip;
pub mod hanging_sign;
pub mod armor_stand;
pub mod flower_pot;
pub mod barrel;
pub mod note_block;

#[cfg(all(feature="qa-stonecutter-core",any(test,feature="qa-stonecutter-runtime")))] pub mod stonecutter_core;
#[cfg(all(feature="qa-stonecutter-core",any(test,feature="qa-stonecutter-runtime")))] pub mod stonecutter_geometry;
#[cfg(feature="qa-stonecutter-native")] pub mod stonecutter_native;
#[cfg(feature="qa-hay-native")] pub mod hay_native;
#[cfg(feature="qa-mycelium-native")] pub mod mycelium_native;

#[cfg(test)]
#[test]
fn stonecutter_preallocation_registry_atlas_legacy_identity(){
    use crate::{block::{BlockId,BlockRegistry,AIR,STONE},item::{ItemId,ItemRegistry,ItemStack,ITEM_PURPUR_BLOCK},
        world::World,math::{IVec3,Vec3},save::{self,PlayerSave},survival::SurvivalState};
    let blocks=BlockRegistry::new();let items=ItemRegistry::new();
    assert_eq!(blocks.len(),if cfg!(feature="qa-mycelium-native"){4206}else if cfg!(feature="qa-spawn-egg-spawner-profile"){4204}else if cfg!(feature="qa-hay-native"){4203}else if cfg!(feature="qa-stonecutter-native"){4198}else if cfg!(feature="qa-common-hopper-oriented-block"){4194}else if cfg!(feature="qa-end-chorus-runtime"){3780}else{3634}); // +porta de ferro 3630..=3633
    for raw in 3700..=3703{assert_eq!(blocks.get(BlockId(raw)),blocks.get(AIR));}
    #[cfg(feature="qa-hay-native")]
    {
        // Preserve the two unused block IDs before the three exact
        // appended hay states. The similarly numbered recovery items
        // are in a separate namespace.
        for raw in 4198..=4199{assert_eq!(blocks.get(BlockId(raw)),blocks.get(AIR));}
        for raw in 4200..=4202{assert_eq!(blocks.get(BlockId(raw)).drop,Some((crate::hay_native::ITEM,1,1)));}
        assert_eq!(items.ids().filter(|id|id.0==4200).count(),1);
    }
    #[cfg(feature="qa-spawn-egg-spawner-profile")] {
        assert_eq!(blocks.get(crate::block::EGG_CONFIGURED_SPAWNER).tiles,blocks.get(crate::block::BLAZE_SPAWNER).tiles);
        assert_eq!(blocks.get(crate::block::EGG_CONFIGURED_SPAWNER).xp_drop,(15,43));
        assert_eq!(blocks.get(crate::block::EGG_CONFIGURED_SPAWNER).drop,None);
    }
    #[cfg(not(feature="qa-spawn-egg-spawner-profile"))] assert_eq!(blocks.get(BlockId(4203)),blocks.get(AIR));
    #[cfg(feature="qa-mycelium-native")] {assert_eq!(items.ids().filter(|id|id.0==4201).count(),1);assert_eq!(blocks.get(BlockId(4204)).drop,Some((crate::item::ITEM_DIRT,1,1)));assert_eq!(blocks.get(BlockId(4205)).drop,Some((crate::item::ITEM_DIRT,1,1)));}
    #[cfg(not(feature="qa-mycelium-native"))] {assert!(items.get(ItemId(4201)).is_none());assert_eq!(blocks.get(BlockId(4204)),blocks.get(AIR));assert_eq!(blocks.get(BlockId(4205)),blocks.get(AIR));}
    assert!(items.get(ItemId(3700)).is_none());
    // Exact intentional five-item extension, independent of all reserved
    // stonecutter/recovery/hay IDs. Any other new ID remains a failure.
    #[cfg(feature="qa-spawn-egg-catalog")] {
        let mut added:Vec<_>=items.ids().filter(|id|id.0>=5000).map(|id|id.0).collect();added.sort_unstable();
        let mut expected=vec![5000,5001,5002,5003,5004];
        #[cfg(feature="qa-spawn-egg-mooshroom")] expected.push(5005);
        #[cfg(feature="qa-spawn-egg-polar-bear")] expected.push(5006);
        #[cfg(feature="qa-spawn-egg-goat-native")] expected.push(5007);
        #[cfg(feature="qa-parrot-egg-native")] expected.push(5008);
        #[cfg(feature="qa-ocelot-egg-native")] expected.push(5009);
        #[cfg(feature="qa-creeper-egg-direct")] expected.push(5010);
        assert_eq!(added,expected);
        for raw in added{let e=crate::spawn_egg::by_item(ItemId(raw)).expect("only selected registry extension");assert_eq!(e.item,ItemId(raw));assert_eq!(items.max_stack(e.item),64);}
    }
    assert!(items.ids().all(|id|id.0<3700||cfg!(feature="qa-stonecutter-native")&&id.0==4194||cfg!(feature="qa-recovery-native-items")&&(id.0==4198||id.0==4199)||cfg!(feature="qa-hay-native")&&id.0==4200||cfg!(feature="qa-mycelium-native")&&id.0==4201||cfg!(feature="qa-spawn-egg-catalog")&&(5000..=5004).contains(&id.0)||cfg!(feature="qa-spawn-egg-mooshroom")&&id.0==5005||cfg!(feature="qa-spawn-egg-polar-bear")&&id.0==5006||cfg!(feature="qa-spawn-egg-goat-native")&&id.0==5007||cfg!(feature="qa-parrot-egg-native")&&id.0==5008||cfg!(feature="qa-ocelot-egg-native")&&id.0==5009||cfg!(feature="qa-creeper-egg-direct")&&id.0==5010));
    assert_eq!(crate::vanilla_model::needed_blockstates().contains(&"stonecutter"),cfg!(feature="qa-stonecutter-native"));
    let atlas=crate::texture::generate_atlas();
    assert_eq!(atlas.len(),crate::texture::atlas_layers() as usize*(crate::texture::TILE_SIZE as usize).pow(2)*4);
    let mut world=World::new(37001);world.set_block_quiet(IVec3::new(4,150,4),STONE);
    let mut survival=SurvivalState::new();survival.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_PURPUR_BLOCK,3));
    let pos=Vec3::new(4.5,151.,4.5);let player=PlayerSave::new(pos,0.,0.,pos,survival);
    let bytes=save::game_to_bytes(&world,Some(&player),&std::collections::HashMap::new());
    assert!(save::game_from_bytes(&bytes).is_ok());
    println!("STONECUTTER_PREALLOCATION_OK registry={} block_free=4 item_free=1 atlas_layers={} atlas_sha={} legacy_sha={}",
        blocks.len(),crate::texture::atlas_layers(),crate::updater::sha256_hex(&atlas),crate::updater::sha256_hex(&bytes));
}

#[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
pub mod stonecutter_station_qa;

#[cfg(test)]
#[test]
fn stonecutter_raw_unknown_claims_refused_without_scope(){
    use crate::{block::BlockId,item::{ItemId,ItemStack,ItemRegistry},world::World,math::{IVec3,Vec3},save::{self,PlayerSave},survival::SurvivalState};
    let reg=ItemRegistry::new();assert!(reg.get(ItemId(3700)).is_none());
    let pos=Vec3::new(2.5,151.,2.5);
    for raw in 3700..=3703{
        let mut world=World::new(37001);world.set_block_quiet(IVec3::new(2,150,2),BlockId(raw));
        let bytes=save::game_to_bytes(&world,None,&Default::default());assert!(save::game_from_bytes(&bytes).is_err());
    }
    let world=World::new(37001);let mut s=SurvivalState::new();s.inventory.slots[0]=Some(ItemStack::new(&reg,ItemId(3700),1));
    let bytes=save::game_to_bytes(&world,Some(&PlayerSave::new(pos,0.,0.,pos,s)),&Default::default());assert!(save::game_from_bytes(&bytes).is_err());
    println!("STONECUTTER_LEGACY_RAW_REFUSED block=4 item=1");
}
#[cfg(feature="qa-player-snowball-core")]
pub mod player_snowball_qa;

#[cfg(feature="qa-player-snowball-flight")]
pub mod snowball_flight_qa;

#[cfg(test)]
mod mesh_bitset_dense_qa;

#[cfg(feature="qa-loom-core")]
pub mod loom_core;

#[cfg(feature="qa-chiseled-bookshelf-core")]
pub mod chiseled_bookshelf;
#[cfg(any(all(test,feature="qa-chiseled-bookshelf-app"),feature="qa-chiseled-bookshelf-runtime"))]
pub(crate) mod chiseled_bookshelf_app_carrier;
#[cfg(feature="qa-chiseled-bookshelf-catalog")]
pub mod chiseled_bookshelf_catalog_qa;
#[cfg(feature="qa-chiseled-bookshelf-runtime")]
pub mod chiseled_bookshelf_runtime;

#[cfg(feature="qa-grindstone-core")]
pub mod grindstone;
#[cfg(feature="qa-masmorra")] pub mod masmorra;
#[cfg(feature="qa-tridente")] pub mod tridente;
#[cfg(feature="qa-aldeia")]
pub mod aldeia_zumbi;

#[cfg(feature="qa-recovery-compass-runtime")]
pub mod recovery_qa;
#[cfg(feature="qa-recovery-native-items")]pub mod recovery_native;
#[cfg(any(feature="qa-recovery-compass-runtime",feature="qa-recovery-native-items"))]
mod recovery_echo_catalog;
#[cfg(test)]
#[test]
fn chiseled_bookshelf_normal_raw_refused(){
    use crate::{block::{BlockId,BlockRegistry,AIR,STONE},item::{ItemRegistry,ItemId,ItemStack},world::World,
        math::{IVec3,Vec3},survival::SurvivalState,save};
    let reg=ItemRegistry::new();let blocks=BlockRegistry::new();
    assert!(reg.ids().all(|id|id.0!=3800));
    #[cfg(not(any(feature="qa-common-hopper-oriented-block",feature="qa-spawn-egg-spawner-profile")))]
    assert!(blocks.len()<3800);
    #[cfg(all(feature="qa-common-hopper-oriented-block",not(feature="qa-spawn-egg-spawner-profile")))]
    assert_eq!(blocks.len(),if cfg!(feature="qa-hay-native"){4203}else if cfg!(feature="qa-stonecutter-native"){4198}else{4194}); // four new states above the unused shelf range
    #[cfg(feature="qa-spawn-egg-spawner-profile")]
    {assert_eq!(blocks.len(),if cfg!(feature="qa-mycelium-native"){4206}else{4204});assert_eq!(crate::block::EGG_CONFIGURED_SPAWNER.0,4203);}
    for raw in 3800..=4055 {assert_eq!(blocks.get(BlockId(raw)),blocks.get(AIR));}
    let mut w=World::new(380021);let p=IVec3::new(2,150,2);
    for raw in [3800,3863,3864,4055]{
        w.set_block_quiet(p,BlockId(raw));
        assert!(save::world_from_bytes(&save::world_to_bytes(&w)).is_err());
    }
    w.set_block_quiet(p,STONE);
    let mut s=SurvivalState::new();s.inventory.slots[0]=Some(ItemStack::new(&reg,ItemId(3800),1));
    let pos=Vec3::new(2.5,151.,2.5);let player=save::PlayerSave::new(pos,0.,0.,pos,s);
    assert!(save::game_from_bytes(&save::game_to_bytes(&w,Some(&player),&Default::default())).is_err());
    let b=save::world_to_bytes(&w);assert_eq!(save::world_to_bytes(&save::world_from_bytes(&b).unwrap()),b);
    println!("CHISELED_SHELF_NORMAL_RESERVED_OK registry_empty=256 raw_blocks=4 raw_item=1 legacy_exact=1");
}

#[cfg(feature="qa-composter-core")]
pub mod composter;
#[cfg(feature="qa-composter-common-native")]
pub mod composter_common;
#[cfg(feature="qa-common-hopper-native")]
pub mod common_hopper;

#[cfg(feature="qa-composter-local-catalog")]
pub mod composter_local_catalog;

#[cfg(feature="qa-composter-rack")]
pub mod composter_rack;

#[cfg(any(feature="qa-composter-shape",feature="qa-composter-common-shape"))]
pub mod composter_shape;

#[cfg(feature="qa-composter-clock")]
pub mod composter_clock;

#[cfg(feature="qa-composter-runtime")]
pub mod composter_runtime;

#[cfg(feature="qa-composter-lifecycle")]
pub mod composter_lifecycle;

#[cfg(feature="qa-composter-hopper-core")]
pub mod composter_hopper;

#[cfg(feature="qa-lily-pad")]
pub mod lily_pad;

#[cfg(feature="qa-swamp-native")]
pub mod swamp_native;

#[cfg(feature="qa-hut-cat-native")]
pub(crate) mod hut_cat_native;

#[cfg(feature="qa-vine-kernel")]
pub mod vine_native;

#[cfg(feature="qa-vine-worldgen")]
pub(crate) mod vine_worldgen;
#[cfg(feature="qa-native-world-clock")]
pub mod native_world_clock;

#[cfg(feature="qa-slime-spawn-core")]
pub mod slime_spawn;
#[cfg(feature="qa-monster-light-native")] mod monster_spawn_light;
#[cfg(feature="qa-creeper-ground-native")] mod creeper_ground;
#[cfg(feature="qa-creeper-finalize-native")] mod creeper_finalize;
#[cfg(feature="qa-creeper-archive-native")] mod creeper_native_archive;
#[cfg(feature="qa-creeper-fuse-core")] mod creeper_fuse_native;
#[cfg(feature="qa-creeper-ignite-held")] mod creeper_ignite_held;
#[cfg(feature="qa-creeper-tick-app")] mod creeper_entity_native;
#[cfg(feature="qa-creeper-game-effect-geometry")] mod creeper_game_effect;
#[cfg(feature="qa-creeper-game-block-effect")] mod creeper_game_block_effect;
#[cfg(feature="qa-creeper-game-block-commit")] mod creeper_game_block_commit;
#[cfg(feature="qa-creeper-game-damage-admission")] mod creeper_game_damage;
#[cfg(feature="qa-creeper-game-damage-admission")] mod creeper_farm_loot;
#[cfg(feature="qa-player-shared-contact-damage")] mod player_contact_damage;
#[cfg(feature="qa-contact-hostile-archive")] mod contact_hostile_archive;
#[cfg(feature="qa-creeper-game-loot")] mod creeper_game_loot;
#[cfg(feature="qa-creeper-target-acquisition")] mod creeper_target_native;
#[cfg(feature="qa-creeper-float-native")] mod creeper_float_native;
#[cfg(feature="qa-creeper-materials")] mod creeper_materials;
#[cfg(feature="qa-creeper-torch-support")] mod creeper_torch_support;
#[cfg(feature="qa-slime-population")]
pub mod slime_population;
#[cfg(feature="qa-slime-biome-catalog")] pub mod slime_biome_catalog;
#[cfg(feature="qa-slime-biome-projection")] pub mod slime_biome_projection;

#[cfg(feature="qa-parrot-contract")] pub(crate) mod parrot_contract;

#[cfg(feature="qa-parrot-archive")] pub(crate) mod parrot_archive;

#[cfg(feature="qa-parrot-native-shoulders")] pub(crate) mod parrot_shoulders;

#[cfg(feature="qa-parrot-natural-scheduler")] pub(crate) mod parrot_natural;

#[cfg(feature="qa-ocelot-trust-core")] pub(crate) mod ocelot_contract;

#[cfg(feature="qa-ocelot-record")] pub(crate) mod ocelot_record;

#[cfg(feature="qa-ocelot-goal-core")] pub(crate) mod ocelot_goal;

#[cfg(feature="qa-ocelot-ground-move")] pub(crate) mod ocelot_ground;

#[cfg(feature="qa-ocelot-spawn-site")] pub(crate) mod ocelot_site;

#[cfg(feature="qa-parrot-party-core")] pub(crate) mod parrot_party;

#[cfg(feature="qa-parrot-perch-core")] pub(crate) mod parrot_perch;
#[cfg(feature="qa-parrot-wander-core")] pub(crate) mod parrot_wander;

#[cfg(feature="qa-ocelot-breed-core")] pub(crate) mod ocelot_breed;

#[cfg(feature="qa-ocelot-court-core")] pub(crate) mod ocelot_court;

#[cfg(feature="qa-ocelot-breed-profile")] pub(crate) mod ocelot_lifecycle;

#[cfg(feature="qa-ocelot-cross-admission")] pub(crate) mod ocelot_admission;
#[cfg(feature="qa-ocelot-natural-core")] pub(crate) mod ocelot_natural;

#[cfg(feature="qa-spawn-egg-catalog")]
pub(crate) mod spawn_egg;

#[cfg(feature="qa-spawn-egg-farm")]
pub(crate) mod spawn_egg_farm;

#[cfg(feature="qa-spawn-egg-spawner-clock")] pub(crate) mod egg_spawner_clock;

#[cfg(feature="qa-spawn-egg-goat-traits")] pub(crate) mod goat_egg_traits;


// Detached map/cartography proof: no normal App, registry or save hook.
#[cfg(any(all(test,feature="qa-cartography-table-session"),feature="qa-cartography-graphics-capability",feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft",feature="qa-cartography-table-native-app"))]
mod cartography_core;
#[cfg(any(all(test,feature="qa-cartography-table-session"),feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft"))]
mod cartography_sampling_core;
#[cfg(any(feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft"))]
mod cartography_world_sample;
#[cfg(any(feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft"))]
mod cartography_raster_tick;
#[cfg(all(test,feature="qa-cartography-app-exploration"))]
mod cartography_exploration_qa;
#[cfg(any(all(test,feature="qa-cartography-table-session"),feature="qa-cartography-graphics-capability",feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft"))]
mod cartography_raster_rgba;
#[cfg(any(all(test,feature="qa-cartography-table-session"),feature="qa-cartography-graphics-capability",feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft",feature="qa-cartography-table-native-app"))]
mod cartography_table_session;

#[cfg(any(all(test,feature="qa-cartography-map2-app"),feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft",feature="qa-cartography-table-native-zoom"))]
mod cartography_item_carrier;

#[cfg(feature="qa-cartography-table-native-app")] pub mod cartography_table_native;
