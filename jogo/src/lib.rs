//! Núcleo do jogo voxel do David (fundação + streaming/iluminação/HUD + subsolo/luz/texturas).
//!
//! Tudo aqui é offline, singleplayer e sem dependências externas: mundo,
//! blocos, geração, meshing, física/colisão, raycast e salvamento.
//! A janela/GPU (`render`, feature opcional) é só uma casca sobre este núcleo.

#[cfg(feature="qa-camaras")]
pub mod camara_desafio;
#[cfg(feature="qa-camaras")]
pub mod omen_qa;
#[cfg(feature="qa-cidade-ancestral")]
pub mod cidade_ancestral;
pub mod alchemy;
pub mod damage_window;
pub mod instant_pending;
pub mod magic_combat_qa;
pub mod witch;
pub mod slime;
pub mod husk;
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
#[cfg(feature = "qa-cat-arena")]
pub mod cat_arena;
pub mod horse;
pub mod cake;
pub mod campfire;
pub mod chunk;
pub mod crafting;
pub mod compass;
pub mod diag;
pub mod launch_root;
pub mod digital;
pub mod dimension;
pub mod ecossistema;
pub mod endgame;
#[cfg(feature="qa-pearl-kinematics")]
pub mod pearl_kinematics;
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

#[cfg(feature="qa-player-snowball-core")]
pub mod player_snowball_qa;

#[cfg(feature="qa-player-snowball-flight")]
pub mod snowball_flight_qa;
#[cfg(feature="qa-player-snowball-damage")]
pub mod snowball_thrown_qa;

#[cfg(feature="qa-player-snowball-target")]
pub mod snowball_target_qa;
