//! Janela + GPU (winit + wgpu). Casca fina sobre o núcleo: câmera em
//! primeira pessoa, movimento, survival (inventário, crafting, vida/fome,
//! drops no mundo, modo criativo por tecla), streaming de chunks
//! ao redor do jogador com geração **e meshing** em threads de trabalho
//! (snapshot com borda, cancelamento por sequência, orçamento de upload
//! por frame), buffers por seção de 16³ com frustum + occlusion culling
//! conservador, presets gráficos Leve/Bonito/Ultra (tecla P; Bonito é o
//! padrão para a GTX 1650, com shadow map do sol de 1024), tela de debug
//! F3, texturas procedurais próprias em texture array, luz por bloco
//! combinada com a hora do dia e a sombra no shader, céu com ciclo
//! dia/noite, névoa casando com o céu e água/vidro translúcidos.
//!
//! Só compila com `--features render`. No Windows, wgpu usa Vulkan ou
//! DirectX 12 — os dois funcionam na GTX 1650. Orçamento pensado para ela:
//! buffers por seção (sem buffer gigante refeito a cada edição), teto de
//! trabalhos em voo nas threads, orçamento de upload por frame e sombra
//! modesta com PCF 4 taps — o resto do visual Bedrock/Dungeons vem do AO
//! embutido no vértice, da cor vibrante e do céu, que custam quase nada.

mod city_banner;
mod phantom_qa;
mod phantom_draw;
#[cfg(feature = "experimental-mesh-sections-app")]
mod mesh_partial;
#[cfg(feature = "experimental-mesh-sections-app")]
mod mesh_ab;
#[cfg(feature = "qa-cat-arena")]
mod cat_arena;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

use crate::block::{
    belt_block, cable_tier, conduit_tier, door_info, facing_from_look, gear_block,
    gearbox_block, is_anvil, is_bed, is_digital_device, is_fluid, is_kinetic_block, is_machine,
    large_gear_block, piston_info, shaft_block, waterwheel_block, CRAFTING_CPU,
    ELECTRIC_MOTOR, HAND_CRANK, HOPPER, MILLSTONE, MIXER, PRESS, SAW, STORAGE_CONTROLLER,
    STORAGE_DRIVE, STORAGE_INTERFACE, STORAGE_TERMINAL,
    shape_boxes, wheat_stage, BlockId, BED_FOOT, BUTTON_OFF, BUTTON_ON, CHEST,
    CRAFTING_TABLE, DIRT, DOOR_LOWER_CLOSED, ENCHANTING_TABLE, FARMLAND, GLASS,
    GRASS, LEVER_OFF, LEVER_ON, PLANKS, REDSTONE_WIRE,
    SAPLING, STONE, STONE_SLAB_BOTTOM, STONE_STAIRS, SUGAR_CANE, TORCH,
    WOOD_SLAB_BOTTOM, WOOD_STAIRS,
};
use crate::enchant::{
    apply_enchant_option, bookshelf_power, enchant_options, is_enchantable, wear_anvil,
    AnvilState, EnchantingState, ANVIL_MAX_COST,
};
use crate::fluid::FluidSystem;
use crate::building::{
    bed_other_half, door_other_half, lantern_placement, probe_bed_respawn, BedRespawnProbe,
    lantern_supported, needs_floor_support, place_bed, place_door, slab_placement,
    stairs_placement, toggle_door, toggle_gate, toggle_trapdoor, trapdoor_placement,
    try_merge_slab, use_bed_for_sleep, SleepResult, SLEEP_MONSTER_RADIUS,
};
use crate::audio::{material_for_block, AudioEngine, MobVoice, Sound};
use crate::redstone::Redstone;
use crate::storage::{world_chest_view, ChestFacing, ChestJoinMode, ChestState};
use crate::crafting::{recipes, CraftingGrid, Recipe};
use crate::dimension::{
    create_portal, extinguish_broken_portals, find_existing_portal, ignite_portal,
    player_in_portal, travel_target, Dimension, DimensionState, PortalTravel,
};
use crate::drops::{split_xp_orbs, update_drops, update_xp_orbs, DroppedItem, XpOrb};
use crate::alchemy::{
    apply_potion_to_mob, apply_potion_to_player, apply_potion_to_wither, is_bottle, is_brewing_ingredient, potion_spec,
    splash_factor, splash_targets, BrewingStandState, EffectKind, PotionKind,
    DRINK_SECS, SPLASH_RADIUS,
};
use crate::farming::{
    can_plant_cane, cane_supported, needs_support, plant_crop, plant_seeds, random_tick,
    FarmRng,
};
use crate::furnace::{is_furnace_fuel, FurnaceClock, FurnaceKind, FurnaceState, FURNACE_STEP_SECS};
use crate::endgame::{
    build_exit_portal, chorus_teleport_target, crystal_explosion_damage, crystal_index_at,
    crystal_positions, eye_throw_velocity, infernal_fortress_center, insert_eye, locator_hint,
    activate_outer_island_chests_with_chest_events, nearest_stronghold, player_in_final_portal, ray_hit_aabb,
    step_projectile, update_dragon,
    EndgameState, Projectile, ProjectileEvent, ProjectileKind, FINAL_ARRIVAL,
};
use crate::mobs::{
    aggro_endermen_by_look, apply_mob_hits, nearest_mob_hit, update_mobs_weather_with_plate_probe, Mob, MobKind,
    Spawner,
};
use crate::ecossistema::{Ambiente, Cause as EcoCause, ClienteEco, Projecao};
use crate::beacon::{
    beacon_amplifier, beacon_covers, beacon_duration, beacon_effect_min_level, beacon_level,
    beacon_range, is_beacon_payment, BeaconState, BEACON_EFFECTS,
};
use crate::flight::{elytra_usable, ROCKET_BOOST_SECS};
use crate::structures::{activate_structures_with_chest_events, StructureState};
use crate::wither::{
    detect_summon, pick_target, update_wither, wither_blast_radius, WitherBoss, WitherTarget,
    WITHER_EFFECT_SECS, WITHER_XP,
};
use crate::weather::{exposed_to_sky, precipitation_at, rain_fill_cauldron, Precipitation, Weather, WeatherKind};
use crate::village::{
    activate_villages_with_chest_events, effective_cost, execute_trade, level_name, trade_offers,
    VillageState,
};
use crate::item::{
    attack_damage, Inventory, ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_CHORUS_FRUIT,
    ITEM_BLAZE_POWDER, ITEM_CARROT, ITEM_COPPER_WIRE, ITEM_ENDER_PEARL, ITEM_EYE_OF_ENDER,
    ITEM_ELYTRA, ITEM_FIREWORK_ROCKET, ITEM_FLINT_AND_STEEL, ITEM_GLASS_BOTTLE, ITEM_LAPIS,
    ITEM_LAVA_BUCKET, ITEM_MELON_SEEDS, ITEM_NETHER_STAR,
    ITEM_NETHER_WART, ITEM_SEEDS, ITEM_WATER_BUCKET,
};
use crate::tech::{
    cable_def, face_index, insert_into_slot, machine_accepts_input, placed_tier_for_item,
    MachineKind,
    TechState,
};
use crate::survival::{
    block_drops, block_xp_drop, damage_held_tool, fall_damage, Breaking, GameMode,
    SurvivalState,
};
use crate::jobs::{GenerationPool, MeshJobResult, MeshPool};
use crate::math::light_space_matrix;
use crate::meshing::ChunkSnapshot;
use crate::occlusion::{
    visible_sections, Connectivity, SectionPos, VisibleCache, SECTIONS_PER_CHUNK,
};
use crate::perf::{
    CpuStages, DebugInfo, FpsMeter, GraphicsPreset, GraphicsSettings, SamplerConfig,
    SamplerFilter, ShadowCache,
};
use crate::shaders::{HUD_SHADER, MENU_ATLAS_SHADER, world_shader, SHADOW_SHADER, SKY_SHADER};
use crate::anim::{crack_stage, drop_pose, mob_pose_phase, ParticleSystem, ViewmodelAnim};
use crate::math::{mat_mul, perspective, view_matrix, Frustum};
use crate::chunk::ChunkPos;
use crate::digital::{cell_tier_for_item, is_storable, Pattern};
use crate::kinetic::{belt_item_local, kinetic_recipe, visual_boxes, KineticKind};
use crate::hud::{
    anvil_hit_test, anvil_layout, build_anvil_ui, build_chest_ui, build_cpu_ui,
    DebugOverlayCache, build_enchant_ui, build_furnace_ui,
    build_inventory_ui,
    brewing_hit_test, brewing_layout, build_boss_bar, build_brewing_ui, build_effect_hud,
    build_air_hud, build_machine_ui, build_terminal_ui,
    build_trade_ui, chest_hit_test, chest_layout_sized, classify_icon,
    creative_clamp_page, creative_hit_test, CreativeOffer,
    creative_layout, creative_page_range, creative_pages,
    cpu_hit_test, cpu_layout, enchant_hit_test, enchant_layout, furnace_hit_test,
    furnace_layout, inventory_hit_test, inventory_layout, terminal_hit_test, terminal_layout,
    trade_hit_test, trade_layout,
    AnvilHit, ArmorKindHint, BrewingHit, ChestHit, CpuHit, CpuPatternView, CreativeHit,
    EffectView,
    EnchantHit, IconHints, IconKind, ToolKindHint,
    EnchantOptionView, FurnaceHit, HudVertex, SlotView, TerminalEntryView, TerminalHit,
    TerminalScroll, TradeHit,
    TradeOfferView, UiHit,
};
use crate::math::{Aabb, IVec3, Vec3};
use crate::meshing::{affected_chunks, Mesh};
use crate::physics::Player;
use crate::raycast::{raycast, raycast_selection};
use crate::save;
use crate::sky::DayCycle;
use crate::streaming::{ChunkStreamer, FrameBudget, StreamConfig, StreamQueue, StreamScheduler};
use crate::world::World;
use crate::keys::{
    drop_stack_pressed, should_capture_pointer, sneak_pressed, sprint_pressed, ui_shift_pressed,
    DoubleTap, ModKey,
};
use crate::shell::{MenuNav, Settings, WorldEntry, GAME_TITLE};

mod shell_ui;
#[cfg(feature = "qa-end-native")]
mod qa_end_native;
mod shulker_box_ui;
mod hopper_ui;
mod ender_chest_ui;
mod boats_ui;
mod minecarts_ui;
mod horses_ui;
mod horse_equipment_ui;
mod campfires_ui;
mod cod_ui;
mod snapshot_probe;
mod terrain_probe;
use shell_ui::{LoadingState, PendingAction, ShellScreen};

const SEED: u64 = 20261212;
const SAVE_PATH: &str = "mundo.dvxl";
/// Paleta do criativo: slot vazio da hotbar coloca este bloco sem consumir.
/// Páginas da paleta do criativo (tecla V alterna): página 0 é a de
/// construção de sempre; página 1 é a tech unificada, para testar a
/// linha sem craftar tudo no survival. Máquina colocada pela paleta
/// entra em baixa voltagem (o tier médio vem do item craftado).
const CREATIVE_PALETTES: [[BlockId; 9]; 9] = [
    [
        PLANKS,
        STONE,
        GLASS,
        TORCH,
        CHEST,
        BED_FOOT,
        DOOR_LOWER_CLOSED,
        REDSTONE_WIRE,
        crate::block::OBSIDIAN,
    ],
    [
        crate::block::GENERATOR,
        crate::block::BATTERY,
        crate::block::CRUSHER,
        crate::block::ELECTRIC_FURNACE,
        crate::block::COMPRESSOR,
        crate::block::CABLE,
        crate::block::CONDUIT,
        crate::block::cable_block(1),
        crate::block::conduit_block(1),
    ],
    // Página 2: armazenamento digital (célula é item, não bloco:
    // crafta ou pega do inventário; o resto da rede está aqui).
    [
        STORAGE_CONTROLLER,
        STORAGE_DRIVE,
        STORAGE_TERMINAL,
        STORAGE_INTERFACE,
        CRAFTING_CPU,
        crate::block::CONDUIT,
        crate::block::GENERATOR,
        crate::block::BATTERY,
        crate::block::CABLE,
    ],
    // Página 3: cinética — fontes e transmissão. Eixo/engrenagem/caixa
    // pegam o eixo da face clicada; roda d'água idem (horizontal).
    [
        crate::block::WATERWHEEL,
        HAND_CRANK,
        ELECTRIC_MOTOR,
        crate::block::SHAFT,
        crate::block::GEAR,
        crate::block::LARGE_GEAR,
        crate::block::GEARBOX,
        crate::block::BATTERY,
        crate::block::GENERATOR,
    ],
    // Página 4: cinética — máquinas, correia (anda para onde você
    // olha) e funil.
    [
        MILLSTONE,
        PRESS,
        MIXER,
        SAW,
        crate::block::BELT,
        HOPPER,
        CHEST,
        crate::block::SHAFT,
        HAND_CRANK,
    ],
    // Página 5: vila — estações de trabalho dos aldeões e caminho.
    [
        crate::block::COMPOSTER,
        crate::block::GRINDSTONE,
        crate::block::LECTERN,
        crate::block::BREWING_STAND,
        crate::block::DIRT_PATH,
        CHEST,
        BED_FOOT,
        DOOR_LOWER_CLOSED,
        TORCH,
    ],
    // Página 6: dimensão final/progressão (moldura vazia para montar
    // portal de teste; olho/pérola são itens craftados).
    [
        crate::block::STONE_BRICKS,
        crate::block::VOID_STONE,
        crate::block::FINAL_FRAME,
        crate::block::END_CRYSTAL,
        crate::block::INFERNAL_BRICKS,
        crate::block::BLAZE_SPAWNER,
        crate::block::CHORUS_STEM,
        crate::block::DRAGON_EGG,
        crate::block::OBSIDIAN,
    ],
    // Página 7: biomas/clima/estruturas (neve, cacto, madeiras de
    // bioma, arenito, TNT, placa, caldeirão, musgo).
    [
        crate::block::SNOW_BLOCK,
        crate::block::CACTUS,
        crate::block::SPRUCE_LOG,
        crate::block::JUNGLE_LOG,
        crate::block::ACACIA_LOG,
        crate::block::SANDSTONE,
        crate::block::TNT,
        crate::block::STONE_PLATE_OFF,
        crate::block::CAULDRON,
    ],
    // Página 8: chefe wither/farol (montar T e pirâmide sem farmar;
    // estrela/élitros/foguete são itens craftados/encontrados).
    [
        crate::block::SOUL_SAND,
        crate::block::WITHER_SKULL,
        crate::block::BEACON,
        crate::block::IRON_BLOCK,
        crate::block::GOLD_BLOCK,
        crate::block::DIAMOND_BLOCK,
        crate::block::EMERALD_BLOCK,
        CHEST,
        crate::block::OBSIDIAN,
    ],
];

/// Configuração do jogo: preset gráfico (P alterna Leve/Bonito/Ultra,
/// +/- ajusta o raio por cima do preset) + orçamentos de streaming.
#[derive(Clone, Copy)]
struct Config {
    preset: GraphicsPreset,
    /// Raio de chunks ativos (vem do preset; +/- sobrescreve).
    radius: i32,
    /// Teto de chunks gerando ao mesmo tempo nas threads de trabalho.
    load_budget: usize,
    /// Chunks prontos inseridos no mundo por frame (relight + fila de mesh).
    insert_budget: usize,
    /// Duração do dia completo, em segundos.
    day_length_secs: f32,
}

impl Config {
    fn settings(&self) -> GraphicsSettings {
        self.preset.settings()
    }
}

impl Default for Config {
    fn default() -> Self {
        let preset = GraphicsPreset::default(); // Bonito, alvo da GTX 1650
        Self {
            preset,
            radius: preset.settings().radius,
            load_budget: 8,
            insert_budget: 4,
            day_length_secs: 600.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuVertex {
    position: [f32; 3],
    normal: [f32; 3],
    color: [f32; 4],
    uv: [f32; 2],
    tile: u32,
    light: [f32; 2],
}

impl From<&crate::meshing::Vertex> for GpuVertex {
    fn from(v:&crate::meshing::Vertex)->Self {
        Self {position:v.position,normal:v.normal,color:v.color,uv:v.uv,tile:v.tile,light:v.light}
    }
}


#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    mvp: [[f32; 4]; 4],
    /// View-projection da luz do sol (shadow map).
    light_mvp: [[f32; 4]; 4],
    /// xyz = câmera, w = início da névoa (blocos).
    camera_pos: [f32; 4],
    /// rgb = cor da névoa (= cor do céu), w = fim da névoa (blocos).
    fog_color: [f32; 4],
    /// rgb = multiplicador de luz do ciclo dia/noite, w = saturação.
    light_color: [f32; 4],
    /// xyz = direção para o sol, w = tempo em segundos (anima o portal).
    sun_dir: [f32; 4],
    /// x = sombra ligada (0/1), y = tamanho do texel (UV), z = força,
    /// w = bias de profundidade.
    shadow_params: [f32; 4],
    /// x = amplitude do vento (preset), y = exposição, z/w reservados.
    anim_params: [f32; 4],
    water_sprite_layers: [u32; 4],
}

fn water_sprite_layers(tick: u32) -> [u32; 4] {
    [u32::from(crate::texture::TILE_WATER_STILL_BASE),
     u32::from(crate::texture::TILE_WATER_FLOW_BASE), tick, 0]
}

/// Uniforms do céu (SKY_SHADER): gradiente, sol/lua/estrelas/nuvens.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SkyUniforms {
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    cam_forward: [f32; 4],
    sun_dir: [f32; 4],
    horizon_color: [f32; 4],
    zenith_color: [f32; 4],
    sun_color: [f32; 4],
    cloud_color: [f32; 4],
    /// x = fase da lua, y = neblina de vale, zw = vento do campo (v11).
    ambience: [f32; 4],
}

type BufferPair = (wgpu::Buffer, wgpu::Buffer, u32);

#[derive(Default)]
struct SectionBuffers {
    opaque: Option<BufferPair>,
    transparent: Option<BufferPair>,
    quads: usize,
}

/// Buffers de um chunk divididos por seção de 16³, com a conectividade
/// do occlusion culling calculada junto com a mesh na thread.
struct ChunkBuffers {
    #[cfg(feature = "experimental-mesh-sections-app")]
    ticket: Option<crate::mesh_publication_probe::Ticket>,
    sections: Vec<SectionBuffers>,
    connectivity: [Connectivity; SECTIONS_PER_CHUNK],
}


type WorldDrawLists<'a, T> = (Vec<(f32, ChunkPos, &'a T)>, Vec<(f32, &'a T)>);

// Mantém a sequência de inserção original de cada classe. O passe de
// sombra é independente e os dois sorts estáveis não mudam.
fn collect_world_draw_lists<'a, T: 'a>(
    sections: impl Iterator<Item = (ChunkPos, usize, usize, Option<&'a T>, Option<&'a T>)>,
    camera: Vec3,
    mut visible: impl FnMut(SectionPos, Aabb) -> bool,
) -> WorldDrawLists<'a, T> {
    let mut opaque = Vec::new();
    let mut transparent = Vec::new();
    for (chunk, section, quads, solid, translucent) in sections {
        let solid = if quads == 0 { None } else { solid };
        if solid.is_none() && translucent.is_none() { continue; }
        let pos = SectionPos::new(chunk, section);
        let (min, max) = pos.bounds();
        if !visible(pos, Aabb { min, max }) { continue; }
        let center = Vec3::new((min.x+max.x)/2., (min.y+max.y)/2., (min.z+max.z)/2.);
        let displacement = center - camera;
        let squared = displacement.dot(displacement);
        if let Some(buffers) = solid { opaque.push((squared, chunk, buffers)); }
        if let Some(buffers) = translucent { transparent.push((squared, buffers)); }
    }
    (opaque, transparent)
}

#[cfg(test)]
mod draw_collection_tests {
    use super::*;
    use std::{hint::black_box, time::Instant};

    type Input = (ChunkPos, usize, usize, Option<u32>, Option<u32>);

    fn old<'a>(
        input: &'a [Input], camera: Vec3, mut visible: impl FnMut(SectionPos, Aabb)->bool,
    ) -> WorldDrawLists<'a, u32> {
        let mut opaque = Vec::new();
        let mut translucent = Vec::new();
        let mut examine = |cp, i| {
            let pos = SectionPos::new(cp,i);
            let (min,max) = pos.bounds();
            if !visible(pos, Aabb { min, max }) { return None; }
            let p = Vec3::new((min.x+max.x)/2.,(min.y+max.y)/2.,(min.z+max.z)/2.) - camera;
            Some(p.dot(p))
        };
        for (cp,i,quads,solid,_) in input {
            if *quads != 0 {
                if let (Some(s), Some(d)) = (solid.as_ref(),examine(*cp,*i)) {
                    opaque.push((d,*cp,s));
                }
            }
        }
        for (cp,i,_,_,trans) in input {
            if let (Some(t),Some(d)) = (trans.as_ref(),examine(*cp,*i)) {
                translucent.push((d,t));
            }
        }
        (opaque,translucent)
    }

    fn fresh<'a>(
        input: &'a [Input], camera: Vec3, visible: impl FnMut(SectionPos, Aabb)->bool,
    ) -> WorldDrawLists<'a,u32> {
        collect_world_draw_lists(input.iter().map(|(cp,i,q,o,t)| (*cp,*i,*q,o.as_ref(),t.as_ref())),
            camera,visible)
    }

    fn ordered(lists: &mut WorldDrawLists<'_,u32>) {
        lists.0.sort_by(|a,b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        lists.1.sort_by(|a,b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    }


    #[test]
    fn draw_lists_keep_real_terrain_order_on_a_camera_trace() {
        use crate::{
            generation::{generate_chunk, terrain_height},
            meshing::mesh_snapshot_sections,
            occlusion::chunk_connectivity,
        };
        let scenes = [(10972397103727567392u64,379,-231), (17,0,0)];
        let mut checks = [0usize;2];
        let mut draws = [0usize;2];
        let mut timings = [Vec::new(),Vec::new()];
        let mut views = 0;
        for (seed,x,z) in scenes {
            let mut world = World::new(seed);
            let center = ChunkPos::from_world(x,z);
            let mut active = HashSet::new();
            for dz in -6..=6 { for dx in -6..=6 {
                let pos = center.offset(dx,dz);
                active.insert(pos);
                world.insert_chunk(generate_chunk(seed,pos));
            }}
            let mut positions: Vec<_> = active.iter().copied().collect();
            positions.sort_unstable_by_key(|cp| (cp.x,cp.z));
            let mut connectivity = HashMap::new();
            let mut input = Vec::new();
            let mut index_counts = Vec::new();
            for cp in positions {
                let chunk = world.chunk(cp).unwrap();
                let snapshot = ChunkSnapshot::capture_world(chunk,&world,Some(seed));
                let meshes = mesh_snapshot_sections(&snapshot,&world.registry);
                let connections = chunk_connectivity(chunk,&world.registry);
                for (i,mesh) in meshes.into_iter().enumerate() {
                    let id = index_counts.len() as u32;
                    connectivity.insert(SectionPos::new(cp,i),connections[i]);
                    index_counts.push([mesh.indices.len(),mesh.transparent_indices.len()]);
                    input.push((cp,i,mesh.quad_count(), (!mesh.indices.is_empty()).then_some(id),
                        (!mesh.transparent_indices.is_empty()).then_some(id)));
                }
            }
            assert_eq!(active.len(), 169);
            for frame in 0..24 {
                let px = x + (frame % 8)-4;
                let pz = z + frame/4 - 3;
                let y = terrain_height(seed,px,pz) as f32 + 4. + (frame % 5) as f32;
                let eye = Vec3::new(px as f32+0.5,y,pz as f32+0.5);
                let angle = frame as f32 * std::f32::consts::TAU / 24.;
                let direction = Vec3::new(angle.sin(), -0.27, angle.cos()).normalized();
                let frustum = Frustum::from_view_proj(mat_mul(perspective(1.22,16./9.,0.1,175.),
                    view_matrix(eye,direction)));
                let visible = visible_sections(eye,&connectivity,&active);
                let check = |sp,bounds| visible.contains(&sp) && frustum.intersects_aabb(bounds);
                let mut base = old(&input, eye, |sp,b| { checks[0]+=1; check(sp,b) });
                let mut cand = fresh(&input, eye, |sp,b| { checks[1]+=1; check(sp,b) });
                ordered(&mut base);
                ordered(&mut cand);
                assert_eq!(base,cand,"câmera real seed={seed} frame={frame}");
                draws[0] += base.0.iter().map(|row| index_counts[*row.2 as usize][0] / 6).sum::<usize>();
                draws[1] += base.1.iter().map(|row| index_counts[*row.1 as usize][1] / 6).sum::<usize>();
                for repeat in 0..10 {
                    for candidate in [repeat % 2 != 0, repeat % 2 == 0] {
                        let start = Instant::now();
                        let mut rows = if candidate { fresh(black_box(&input),eye,check) }
                                       else { old(black_box(&input),eye,check) };
                        ordered(&mut rows);
                        black_box(rows);
                        timings[usize::from(candidate)].push(start.elapsed().as_nanos());
                    }
                }
                views += 1;
            }
        }
        assert!(draws.into_iter().all(|n| n > 0));
        assert!(checks[1] < checks[0]);
        for samples in &mut timings { samples.sort_unstable(); }
        let n = timings[0].len();
        println!("DRAW_REAL_TERRAIN_OK worlds=2 radius=6 views={views} opaque_quads={} transparent_quads={} old_checks={} new_checks={}",
            draws[0],draws[1],checks[0],checks[1]);
        println!("DRAW_REAL_TERRAIN_CPU_NS samples={n} before_p50={} after_p50={} before_p95={} after_p95={}",
            timings[0][n/2],timings[1][n/2],timings[0][n*95/100],timings[1][n*95/100]);
    }

    #[test]
    fn draw_lists_agree_including_equal_distances_and_water() {
        let mut scenes: Vec<Vec<Input>> = vec![Vec::new(), Vec::new(), Vec::new()];
        let mut selected = HashSet::new();
        let mut index = 0u32;
        for z in -6i32..=6 { for x in -6i32..=6 {
            let cp = ChunkPos::new(x,z);
            for i in 0..SECTIONS_PER_CHUNK {
                index += 1;
                if (x * x + z + i as i32) % 3 != 0 { selected.insert(SectionPos::new(cp,i)); }
                let full = i <= 9 || index % 11 == 0;
                for (scene, data) in scenes.iter_mut().enumerate() {
                    let opaque = full && (scene != 0 || i < 8);
                    let water = match scene { 0 => false, 1 => i == 7 || i == 8, _ => index % 3 == 0 };
                    // Inclui buffer translúcido mesmo quando quads=0.
                    data.push((cp,i,usize::from(opaque) * 37,opaque.then_some(index),water.then_some(index+3000)));
                }
            }
        }}
        let mut old_checks = 0;
        let mut new_checks = 0;
        let mut verified = 0;
        for (scene,input) in scenes.iter().enumerate() {
            for view_idx in 0..12 {
                let camera = Vec3::new(0.5+view_idx as f32*2.,121.5,(6-view_idx) as f32*3.);
                let forward = if view_idx % 2 == 0 { Vec3::new(0.,0.,-1.) } else { Vec3::new(1.,0.,0.) };
                let frustum = Frustum::from_view_proj(mat_mul(perspective(1.22,16./9.,0.1,180.),
                    view_matrix(camera,forward)));
                let check = |sp, bounds| (view_idx % 3 == 0 || selected.contains(&sp)) && frustum.intersects_aabb(bounds);
                let mut base = old(input,camera,|sp,bounds| { old_checks+=1; check(sp,bounds) });
                let mut candidate = fresh(input,camera,|sp,bounds| { new_checks+=1; check(sp,bounds) });
                assert!(!base.0.is_empty());
                if scene == 0 { assert!(base.1.is_empty()); } else { assert!(!base.1.is_empty()); }
                assert_eq!(base,candidate, "sequência anterior ao sort");
                ordered(&mut base);
                ordered(&mut candidate);
                assert_eq!(base,candidate, "ordens efetivamente enviadas aos dois passes");
                verified += 1;
            }
        }
        // Todas entram e o centro da câmera cria empate exato entre duas seções.
        let a = ChunkPos::new(0,0);
        let b = ChunkPos::new(-1,0);
        let tied = [(a,0,1,Some(1),Some(2)), (b,0,1,Some(3),Some(4))];
        let mut equal = fresh(&tied,Vec3::new(0.,8.,8.),|_,_| true);
        assert_eq!(equal.0[0].0,equal.0[1].0);
        ordered(&mut equal);
        assert_eq!(equal.0.iter().map(|row| *row.2).collect::<Vec<_>>(),[1,3]);
        assert_eq!(equal.1.iter().map(|row| *row.1).collect::<Vec<_>>(),[2,4]);
        assert!(new_checks < old_checks * 3 / 4);
        println!("DRAW_LIST_EXACT_OK views={verified} old_checks={old_checks} new_checks={new_checks} ties=2");
        let camera = Vec3::new(5.,121.5,9.);
        let frustum = Frustum::from_view_proj(mat_mul(perspective(1.22,16./9.,0.1,180.),
            view_matrix(camera,Vec3::new(0.,0.,-1.))));
        let check = |sp,bounds| selected.contains(&sp) && frustum.intersects_aabb(bounds);
        for (scene,input) in scenes.iter().enumerate() {
            let mut before = Vec::new();
            let mut after = Vec::new();
            for round in 0..110 {
                let measure = |candidate| {
                    let start = Instant::now();
                    let rows = if candidate { fresh(black_box(input),camera,check) } else { old(black_box(input),camera,check) };
                    black_box(rows);
                    start.elapsed().as_nanos()
                };
                let (b,a) = if round % 2 == 0 { (measure(false),measure(true)) }
                            else { let a=measure(true); (measure(false),a) };
                if round >= 10 { before.push(b); after.push(a); }
            }
            before.sort_unstable();
            after.sort_unstable();
            println!("DRAW_LIST_CPU_NS scene={scene} before_p50={} after_p50={} before_p95={} after_p95={}",
                before[49],after[49],before[94],after[94]);
        }
    }
}

/// Contadores do último desenho, para a tela de debug F3.
#[derive(Clone, Copy, Debug, Default)]
struct DrawStats {
    chunks_drawn: usize,
    sections_drawn: usize,
    sections_total: usize,
    quads_drawn: usize,
    shadow_sections: usize,
    shadow_quads: usize,
    hud_vertices: usize,
    entity_vertices: usize,
}

struct Gfx {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    transparent_pipeline: wgpu::RenderPipeline,
    hud_pipeline: wgpu::RenderPipeline,
    menu_icon_pipeline: Option<(wgpu::RenderPipeline,wgpu::BindGroup)>,
    shadow_pipeline: wgpu::RenderPipeline,
    sky_pipeline: wgpu::RenderPipeline,
    sky_uniform_buffer: wgpu::Buffer,
    sky_bind_group: wgpu::BindGroup,
    /// Mão/item em primeira pessoa (viewmodel), refeito por frame.
    viewmodel_buffer: wgpu::Buffer,
    uniform_buffer: wgpu::Buffer,
    shadow_uniform_buffer: wgpu::Buffer,
    /// Uniforms próprios da mão/item. NUNCA reutilizar o
    /// `uniform_buffer` do mundo para o viewmodel: `queue.write_buffer`
    /// não entra no encoder, ele é executado antes do próximo
    /// `submit` — escrever os uniforms da mão no buffer do mundo
    /// depois de gravar o passe do mundo faz o mundo inteiro ser
    /// desenhado com a projeção da mão (câmera na origem, far 10):
    /// o terreno some e só aparece uma faixa de geometria perto da
    /// origem no topo da tela (bug real de 2026-12-12).
    viewmodel_uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    viewmodel_bind_group: wgpu::BindGroup,
    shadow_bind_group: wgpu::BindGroup,
    bind_layout: wgpu::BindGroupLayout,
    #[allow(dead_code)] // guardado para recriar o bind group se precisar
    shadow_bind_layout: wgpu::BindGroupLayout,
    atlas_view: wgpu::TextureView,
    drop_layer_limit: u32,
    banner_atlas: Option<(wgpu::Texture, u32, u32)>,
    phantom_tile: Option<u32>,
    #[cfg(feature = "qa-cat-arena")]
    cat_atlas: Option<crate::cat_qa::visual::atlas::CatAtlas>,
    shadow_view: wgpu::TextureView,
    shadow_resolution: u32,
    depth_view: wgpu::TextureView,
    chunks: HashMap<ChunkPos, ChunkBuffers>,
    #[cfg(feature = "experimental-mesh-sections-app")]
    mesh_device_lost: Arc<std::sync::atomic::AtomicBool>,
    /// Sobe a cada upload/remoção/limpeza de chunk: invalida o cache
    /// de occlusion e o shadow map (casters/conectividade mudaram).
    chunk_version: u64,
    /// Cache do shadow map (ver perf::ShadowCache).
    shadow_cache: ShadowCache,
    hud_buffer: wgpu::Buffer,
    hud_backdrop: Option<(wgpu::Buffer, (u32, usize), u32)>,
    /// Cubos dos itens dropados, refeitos por frame (poucos, baratos).
    entity_buffer: wgpu::Buffer,
    /// Frames apresentados; o primeiro vai para o jogo.log (prova de
    /// que a GPU desenhou, nao so inicializou).
    frames_presented: u64,
}

const ENTITY_CAPACITY: usize = 65536; // drops + orbes + mobs + partículas (600x36 vértices no Bonito)

// HUD + texto F3. Com pacote externo, cada ícone 16×16 vira até
// 256 quads (1536 vértices): baú cheio (63 slots) passa de 98 mil,
// então o teto antigo de 65536 truncava a tela. 262144 vértices
// são ~6 MB de buffer, folga de sobra na GTX 1650.
const HUD_CAPACITY: usize = 262144;

impl Gfx {
    /// Tenta os backends em ordem segura, registrando cada tentativa no
    /// jogo.log: DX12, depois Vulkan, depois OpenGL/GL. Antes era
    /// `Backends::all()` + `expect`: o wgpu escolhia sozinho e qualquer
    /// falha (adapter, device, shader/pipeline no backend escolhido)
    /// derrubava o processo com a janela branca, sem chance de tentar
    /// o próximo backend nem de deixar rastro.
    fn new(window: Arc<Window>) -> Result<Self, String> {
        let attempts: [(&str, wgpu::Backends); 3] = [
            ("DX12", wgpu::Backends::DX12),
            ("Vulkan", wgpu::Backends::VULKAN),
            ("OpenGL/GL", wgpu::Backends::GL),
        ];
        let mut errors: Vec<String> = Vec::new();
        for (name, backends) in attempts {
            crate::diag::set_stage(&format!("gpu: tentando backend {name}"));
            let window_clone = window.clone();
            // Panic de driver/wgpu num backend nao pode impedir tentar
            // o proximo: captura, registra (o panic hook ja gravou) e segue.
            let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                Self::try_new(window_clone, name, backends)
            }));
            match attempt {
                Ok(Ok(gfx)) => {
                    crate::diag::info(&format!("gpu: backend {name} funcionou"));
                    return Ok(gfx);
                }
                Ok(Err(e)) => {
                    crate::diag::warn(&format!("gpu: backend {name} falhou: {e}"));
                    errors.push(format!("{name}: {e}"));
                }
                Err(payload) => {
                    let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                        s.to_string()
                    } else if let Some(s) = payload.downcast_ref::<String>() {
                        s.clone()
                    } else {
                        "panic sem mensagem".to_string()
                    };
                    crate::diag::warn(&format!(
                        "gpu: backend {name} deu panic ({msg}); tentando o proximo"
                    ));
                    errors.push(format!("{name}: panic: {msg}"));
                }
            }
        }
        Err(format!(
            "nenhum backend grafico funcionou neste PC. Tentativas:\n{}",
            errors.join("\n")
        ))
    }

    fn try_new(
        window: Arc<Window>,
        backend_name: &str,
        backends: wgpu::Backends,
    ) -> Result<Self, String> {
        let size = window.inner_size();
        crate::diag::info(&format!(
            "gpu[{backend_name}]: janela {}x{}, criando instancia",
            size.width, size.height
        ));
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("criar surface: {e}"))?;
        crate::diag::info(&format!("gpu[{backend_name}]: surface criada, pedindo adapter"));

        // GPU dedicada primeiro; se nao vier, integrada; por ultimo o
        // adapter de software, so para o jogo abrir e diagnosticar.
        let mut adapter = None;
        for (label, power, fallback) in [
            ("alta performance", wgpu::PowerPreference::HighPerformance, false),
            ("baixo consumo", wgpu::PowerPreference::LowPower, false),
            ("software (fallback)", wgpu::PowerPreference::LowPower, true),
        ] {
            let found = pollster::block_on(instance.request_adapter(
                &wgpu::RequestAdapterOptions {
                    power_preference: power,
                    compatible_surface: Some(&surface),
                    force_fallback_adapter: fallback,
                },
            ));
            match found {
                Some(a) => {
                    crate::diag::info(&format!(
                        "gpu[{backend_name}]: adapter obtido ({label})"
                    ));
                    adapter = Some(a);
                    break;
                }
                None => crate::diag::warn(&format!(
                    "gpu[{backend_name}]: nenhum adapter de {label}"
                )),
            }
        }
        let adapter = adapter.ok_or_else(|| "nenhuma GPU compativel encontrada".to_string())?;
        let info = adapter.get_info();
        crate::diag::info(&format!(
            "gpu[{backend_name}]: adapter nome={:?} backend={:?} tipo={:?} vendor=0x{:04x} device=0x{:04x} driver={:?} driver_info={:?}",
            info.name, info.backend, info.device_type, info.vendor, info.device,
            info.driver, info.driver_info
        ));
        let adapter_limits = adapter.limits();
        crate::diag::info(&format!(
            "gpu[{backend_name}]: limites max_texture_array_layers={} max_texture_dimension_2d={} max_buffer_size={} max_bind_groups={}",
            adapter_limits.max_texture_array_layers,
            adapter_limits.max_texture_dimension_2d,
            adapter_limits.max_buffer_size,
            adapter_limits.max_bind_groups
        ));
        if adapter_limits.max_texture_array_layers < crate::texture::ATLAS_LAYERS + 256 {
            return Err(format!(
                "adapter suporta so {} camadas de texture array; o atlas precisa de {}",
                adapter_limits.max_texture_array_layers,
                crate::texture::ATLAS_LAYERS
            ));
        }

        // Limites do proprio adapter, nao os padroes do wgpu: pedir
        // limite acima do que um backend (ex.: GL) suporta faz o
        // request_device falhar mesmo com GPU boa no outro backend.
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("jogo-voxel"),
                required_features: wgpu::Features::empty(),
                required_limits: adapter_limits,
                memory_hints: wgpu::MemoryHints::default(),
            },
            None,
        ))
        .map_err(|e| format!("criar device wgpu: {e}"))?;
        crate::diag::info(&format!("gpu[{backend_name}]: device criado"));

        // Erro de validacao do wgpu nao pode virar panic silencioso:
        // registra no jogo.log e o jogo tenta seguir / o proximo backend.
        device.on_uncaptured_error(Box::new(|error| {
            crate::diag::error(&format!("gpu: erro nao capturado do wgpu: {error}"));
        }));
        #[cfg(feature = "experimental-mesh-sections-app")]
        let mesh_device_lost = Arc::new(std::sync::atomic::AtomicBool::new(false));
        #[cfg(feature = "experimental-mesh-sections-app")]
        let lost_flag = mesh_device_lost.clone();
        device.set_device_lost_callback(move |reason, message| {
            #[cfg(feature = "experimental-mesh-sections-app")]
            lost_flag.store(true, std::sync::atomic::Ordering::Release);
            crate::diag::error(&format!(
                "gpu: device perdido ({reason:?}): {message}"
            ));
        });
        // Escopos de erro cobrem shaders/pipelines/texturas abaixo: se
        // este backend rejeitar algo, a tentativa falha com o motivo
        // registrado e o proximo backend entra, em vez de fechar tudo.
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);

        let caps = surface.get_capabilities(&adapter);
        crate::diag::info(&format!(
            "gpu[{backend_name}]: surface formatos={:?} alpha={:?} present={:?}",
            caps.formats, caps.alpha_modes, caps.present_modes
        ));
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| "surface sem nenhum formato compativel".to_string())?;
        let alpha_mode = caps
            .alpha_modes
            .first()
            .copied()
            .unwrap_or(wgpu::CompositeAlphaMode::Auto);
        let present_mode = terrain_probe::present_mode(&caps.present_modes, terrain_probe::Mode::from_env().is_some());
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        crate::diag::info(&format!(
            "gpu[{backend_name}]: configurando surface {}x{} formato={format:?} alpha={alpha_mode:?} present={present_mode:?}",
            config.width, config.height
        ));
        surface.configure(&device, &config);
        crate::diag::set_stage(&format!(
            "gpu[{backend_name}]: criando shaders, atlas e pipelines"
        ));

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("voxel"),
            source: wgpu::ShaderSource::Wgsl(world_shader().into()),
        });
        let hud_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hud"),
            source: wgpu::ShaderSource::Wgsl(HUD_SHADER.into()),
        });
        let shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sombra-sol"),
            source: wgpu::ShaderSource::Wgsl(SHADOW_SHADER.into()),
        });
        let sky_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ceu"),
            source: wgpu::ShaderSource::Wgsl(SKY_SHADER.into()),
        });
        let sky_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms-ceu"),
            size: std::mem::size_of::<SkyUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sky_bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ceu-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let sky_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ceu-bind"),
            layout: &sky_bind_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: sky_uniform_buffer.as_entire_binding(),
            }],
        });
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms-sombra"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Buffer separado para os uniforms da mão/item (ver o campo
        // `viewmodel_uniform_buffer`): compartilhar o do mundo quebra
        // o passe do mundo inteiro por causa da ordem do write_buffer.
        let viewmodel_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms-viewmodel"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Atlas procedural próprio: texture array 16x16, um tile por
        // camada, mipmaps gerados em CPU (texture.rs). Amostragem com
        // repetição para o UV em unidades de bloco do greedy meshing.
        // Atlas procedural + pacote de texturas externo local, se o
        // David colocou um ao lado do executável (texpack.rs: nada
        // de asset de terceiros embutido; sem pacote, procedural).
        // Dados/modelos vanilla do arquivo do David: bake uma vez na
        // abertura, antes do primeiro frame (log de cobertura no
        // jogo.log). Sem arquivo, tudo próprio.
        let _ = crate::vanilla_data::global();
        let qa_atlas = terrain_probe::Mode::from_env().map(|_| Instant::now());
        let mut atlas_data = crate::texture::generate_atlas();
        let qa_apply = qa_atlas.map(|start| (start.elapsed(), Instant::now()));
        let pack_tiles = crate::texpack::apply_to_atlas(&mut atlas_data);
        if let Some((generated, applied)) = qa_apply {
            crate::diag::info(&format!("Atlas QA: gerar {:.2} ms / aplicar {:.2} ms / {} bytes na base (nao e tempo de frame)",
                generated.as_secs_f64()*1000., applied.elapsed().as_secs_f64()*1000., atlas_data.len()));
        }
        if pack_tiles > 0 {
            crate::diag::info(&format!(
                "atlas: {pack_tiles} tiles do pacote externo (resto procedural)"
            ));
        }
        // Camadas extras de sprite dos itens (viewmodel extrudado):
        // construídas uma vez aqui, com o atlas já montado (pacote
        // do David aplicado), e anexadas depois das camadas normais.
        let sprite_atlas = crate::viewmodel::inicializar_sprite_atlas(&atlas_data);
        let max_layers = device.limits().max_texture_array_layers;
        if sprite_atlas.uv_debug_camada >= max_layers {
            return Err(format!("atlas de itens exige {} camadas, adaptador suporta {max_layers}",
                sprite_atlas.uv_debug_camada + 1));
        }
        // Extras de drop são opcionais: não elevam a exigência do atlas
        // da mão em adaptadores com menos camadas.
        let want_phantom = std::env::var_os(crate::phantom_arena::ROOT_ENV).is_some()
            && std::env::var_os("TECHCRAFT_JAVA_REF").is_some();
        let want_banners = std::env::var_os(save::end_city_profile::QA_CITY_ROOT_ENV).is_some();
        let available = max_layers - (sprite_atlas.uv_debug_camada + 1);
        let reserved = available.min(u32::from(want_phantom)
            + if want_banners { city_banner::MAX_TILES } else { 0 });
        let total_layers = sprite_atlas.total_camadas().min(max_layers - reserved);
        let drop_layer_limit = total_layers;
        let bytes = (crate::texture::TILE_SIZE * crate::texture::TILE_SIZE * 4) as usize;
        let used = (total_layers - sprite_atlas.primeira_camada) as usize * bytes;
        atlas_data.extend_from_slice(&sprite_atlas.camadas[..used]);
        let (total_layers,phantom_tile) = {
            let mut tile=None;
            if want_phantom
                && total_layers<device.limits().max_texture_array_layers
                && total_layers<u16::MAX.into()
            {
                if let Some(path)=std::env::var_os("TECHCRAFT_JAVA_REF") {
                    match crate::texpack::load_local_phantom_sheet(Path::new(&path)) {
                        Ok(sheet)=>{tile=Some(total_layers);atlas_data.extend_from_slice(&sheet.rgba);}
                        Err(error)=>crate::diag::warn(&format!("phantom QA sem folha local: {error}")),
                    }
                }
            }
            (total_layers+u32::from(tile.is_some()),tile)
        };
        let banner_layers = if want_banners {
            city_banner::MAX_TILES.min(device.limits().max_texture_array_layers.saturating_sub(total_layers))
        } else { 0 };
        #[cfg(feature = "qa-cat-arena")]
        let (total_layers, cat_atlas) = {
            let opted_in = std::env::var_os(crate::cat_arena::ROOT_ENV).is_some_and(|root| {
                let root = Path::new(&root);
                let path = root.join("mundos").join(crate::cat_arena::SLUG).join(crate::shell::WORLD_SAVE_FILE);
                crate::cat_arena::scoped(&path, root)
            });
            let source = std::env::var_os("TECHCRAFT_JAVA_REF");
            let atlas = match crate::cat_qa::visual::atlas::CatAtlas::append(
                &mut atlas_data, max_layers, banner_layers, opted_in, source.as_deref().map(Path::new),
            ) {
                Ok(atlas) => atlas,
                Err(error) => {
                    crate::diag::warn(&format!("gato QA sem folha local: {error}"));
                    None
                }
            };
            (total_layers + u32::from(atlas.is_some()), atlas)
        };
        crate::diag::info(&format!(
            "viewmodel: {} sprites extrudados em cache ({} camadas de atlas)",
            sprite_atlas.itens.len(),
            total_layers
        ));
        let atlas_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas-procedural"),
            size: wgpu::Extent3d {
                width: crate::texture::TILE_SIZE,
                height: crate::texture::TILE_SIZE,
                depth_or_array_layers: total_layers + banner_layers,
            },
            mip_level_count: crate::texture::MIP_LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut mip_scratch=crate::texture::MipScratch::new();
        for tile in 0..total_layers as u16 {
            mip_scratch.visit(&atlas_data, tile, |level, side, data| {
                queue.write_texture(
                    wgpu::ImageCopyTexture {
                        texture: &atlas_texture,
                        mip_level: level,
                        origin: wgpu::Origin3d { x: 0, y: 0, z: tile as u32 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    data,
                    wgpu::ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(side * 4),
                        rows_per_image: Some(side),
                    },
                    wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
                );
            });
        }
        let atlas_view = atlas_texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("atlas-procedural"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        // ATENCAO (causa da janela branca de 2026-12-12): anisotropia
        // maior que 1 com filtro Nearest e invalido no wgpu e derruba
        // o processo. A configuracao vem de perf.rs, testada sem GPU.
        let atlas_sampler =
            Self::make_atlas_sampler(&device, GraphicsPreset::default().settings());

        // Shadow map do sol (preset Bonito = 1024; Leve desliga no
        // uniform, Ultra sobe para 2048 via apply_graphics_settings).
        let shadow_resolution = GraphicsPreset::default().settings().shadow_resolution;
        let shadow_view = Self::make_shadow_view(&device, shadow_resolution.max(256));
        let shadow_sampler =
            Self::make_shadow_sampler(&device, GraphicsPreset::default().settings());

        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let shadow_bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sombra-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&atlas_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
        // Mesmo layout/atlas/sombra do mundo, só troca o buffer de
        // uniforms: é isso que isola a projeção da mão da do mundo.
        let viewmodel_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewmodel-bind"),
            layout: &bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: viewmodel_uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&atlas_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
        let shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sombra-bind"),
            layout: &shadow_bind_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: shadow_uniform_buffer.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&bind_layout],
            push_constant_ranges: &[],
        });

        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32x3, 2 => Float32x4,
                3 => Float32x2, 4 => Uint32, 5 => Float32x2
            ],
        };
        let make_world_pipeline = |label: &str,
                                   blend: wgpu::BlendState,
                                   depth_write: bool,
                                   cull: Option<wgpu::Face>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: "vs_main",
                    compilation_options: Default::default(),
                    buffers: &[vertex_layout.clone()],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: "fs_main",
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: depth_write,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let pipeline =
            make_world_pipeline("voxel-opaco", wgpu::BlendState::REPLACE, true, Some(wgpu::Face::Back));
        // Translúcido: blend, sem escrever profundidade (senão a água esconde
        // o que está atrás dela), sem cull (ver a superfície de baixo também).
        let transparent_pipeline =
            make_world_pipeline("voxel-translucido", wgpu::BlendState::ALPHA_BLENDING, false, None);

        fn make_hud_pipeline(device:&wgpu::Device,format:wgpu::TextureFormat,
            label:&str,layout:&wgpu::PipelineLayout,shader:&wgpu::ShaderModule) -> wgpu::RenderPipeline {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: "vs_hud",
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<HudVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: "fs_hud",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
            })
        }
        let hud_pipeline = make_hud_pipeline(&device,format,"hud",&pipeline_layout,&hud_shader);
        let menu_icon_pipeline = crate::texpack::global().and_then(|pack| {
            let img=pack.menu_icon_atlas()?;
            let size=wgpu::Extent3d {width:img.width,height:img.height,depth_or_array_layers:1};
            let max=device.limits().max_texture_dimension_2d;
            if size.width>max || size.height>max { return None; }
            let atlas=device.create_texture(&wgpu::TextureDescriptor {
                label:Some("menu-icones-locais"),size,mip_level_count:1,sample_count:1,
                dimension:wgpu::TextureDimension::D2,
                // Os vértices antigos passavam RGB/255 ao mesmo target;
                // Unorm reproduz esses valores sem conversão sRGB extra.
                format:wgpu::TextureFormat::Rgba8Unorm,
                usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,
                view_formats:&[],
            });
            queue.write_texture(wgpu::ImageCopyTexture {texture:&atlas,mip_level:0,
                origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},&img.rgba,
                wgpu::ImageDataLayout {offset:0,bytes_per_row:Some(img.width*4),rows_per_image:Some(img.height)},size);
            let view=atlas.create_view(&wgpu::TextureViewDescriptor::default());
            let binding=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label:Some("menu-icones-bind-layout"), entries:&[wgpu::BindGroupLayoutEntry {
                    binding:0,visibility:wgpu::ShaderStages::FRAGMENT,
                    ty:wgpu::BindingType::Texture { sample_type:wgpu::TextureSampleType::Float {filterable:false},
                        view_dimension:wgpu::TextureViewDimension::D2,multisampled:false }, count:None,
                }],
            });
            let group=device.create_bind_group(&wgpu::BindGroupDescriptor {
                label:Some("menu-icones-bind"), layout:&binding, entries:&[wgpu::BindGroupEntry {
                    binding:0,resource:wgpu::BindingResource::TextureView(&view),
                }],
            });
            let layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label:Some("menu-icones-pipeline-layout"),bind_group_layouts:&[&binding],push_constant_ranges:&[],
            });
            let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label:Some("menu-icones-shader"),source:wgpu::ShaderSource::Wgsl(MENU_ATLAS_SHADER.into()),
            });
            let pipeline=make_hud_pipeline(&device,format,"menu-icones",&layout,&shader);
            crate::hud::enable_gpu_menu_pack(pack);
            Some((pipeline,group))
        });

        // Céu: triângulo fullscreen sem buffer, DEPOIS dos opacos, sem
        // escrever profundidade (z=1, LessEqual): só passa onde a
        // profundidade continua no fundo (1.0), ou seja, só nos pixels
        // de céu visível. Antes era Always desenhado primeiro e o fbm
        // das nuvens rodava na tela inteira, inclusive atrás do mundo
        // — custo fullscreen à toa que pesou no FPS do Bonito.
        let sky_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ceu-layout-pipeline"),
            bind_group_layouts: &[&sky_bind_layout],
            push_constant_ranges: &[],
        });
        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ceu"),
            layout: Some(&sky_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &sky_shader,
                entry_point: "vs_sky",
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &sky_shader,
                entry_point: "fs_sky",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        // Pipeline só de profundidade para o shadow map: mesmo buffer de
        // vértices das seções (só a posição é lida), sem fragmento.
        let shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sombra-layout-pipeline"),
                bind_group_layouts: &[&shadow_bind_layout],
                push_constant_ranges: &[],
            });
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sombra-sol"),
            layout: Some(&shadow_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shadow_shader,
                entry_point: "vs_shadow",
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<GpuVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    // Posição + tile (offset 48 no GpuVertex): a sombra
                    // das folhas balança com o mesmo vento do mundo.
                    attributes: &[
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x3,
                            offset: 0,
                            shader_location: 0,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Uint32,
                            offset: 48,
                            shader_location: 4,
                        },
                    ],
                }],
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                // Sem cull: folha/vidro fino também projeta, e face de
                // costas fechando o volume evita vazamento de luz.
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let hud_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hud-vertices"),
            size: (HUD_CAPACITY * std::mem::size_of::<HudVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let entity_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("drops-vertices"),
            size: (ENTITY_CAPACITY * std::mem::size_of::<GpuVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let viewmodel_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewmodel-vertices"),
            size: (4096 * std::mem::size_of::<GpuVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let depth_view = Self::make_depth(&device, config.width, config.height);
        let gfx = Self {
            window,
            surface,
            device,
            queue,
            config,
            pipeline,
            transparent_pipeline,
            hud_pipeline,
            menu_icon_pipeline,
            shadow_pipeline,
            sky_pipeline,
            sky_uniform_buffer,
            sky_bind_group,
            viewmodel_buffer,
            uniform_buffer,
            shadow_uniform_buffer,
            viewmodel_uniform_buffer,
            bind_group,
            viewmodel_bind_group,
            shadow_bind_group,
            bind_layout,
            shadow_bind_layout,
            atlas_view,
            drop_layer_limit,
            banner_atlas: (banner_layers != 0).then_some((atlas_texture, total_layers, banner_layers)),
            phantom_tile,
            #[cfg(feature = "qa-cat-arena")]
            cat_atlas,
            shadow_view,
            shadow_resolution,
            depth_view,
            chunks: HashMap::new(),
            #[cfg(feature = "experimental-mesh-sections-app")]
            mesh_device_lost,
            chunk_version: 0,
            shadow_cache: ShadowCache::default(),
            hud_buffer,
            hud_backdrop: None,
            entity_buffer,
            frames_presented: 0,
        };
        // Fecha os escopos de erro abertos apos o device: shader ou
        // pipeline rejeitado neste backend vira erro tratavel (e o
        // proximo backend e tentado), nao janela branca que fecha.
        let _ = gfx.device.poll(wgpu::Maintain::Wait);
        let oom_error = pollster::block_on(gfx.device.pop_error_scope());
        let validation_error = pollster::block_on(gfx.device.pop_error_scope());
        if let Some(error) = validation_error {
            return Err(format!("validacao wgpu na inicializacao: {error}"));
        }
        if let Some(error) = oom_error {
            return Err(format!("sem memoria de GPU na inicializacao: {error}"));
        }
        crate::diag::info(&format!(
            "gpu[{backend_name}]: shaders, atlas e pipelines criados sem erro de validacao"
        ));
        Ok(gfx)
    }

    fn make_shadow_view(device: &wgpu::Device, resolution: u32) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("shadow-map-sol"),
                size: wgpu::Extent3d {
                    width: resolution.max(1),
                    height: resolution.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
    }

    fn wgpu_filter(filter: SamplerFilter) -> wgpu::FilterMode {
        match filter {
            SamplerFilter::Nearest => wgpu::FilterMode::Nearest,
            SamplerFilter::Linear => wgpu::FilterMode::Linear,
        }
    }

    /// Unico lugar que cria sampler do atlas. A configuracao pura vem
    /// de `GraphicsSettings::atlas_sampler` (Nearest + anisotropia 1);
    /// se um dia alguem montar combinacao invalida, o log avisa e a
    /// anisotropia e forcada para 1 em vez de derrubar o jogo.
    fn make_atlas_sampler(device: &wgpu::Device, settings: GraphicsSettings) -> wgpu::Sampler {
        let mut config: SamplerConfig = settings.atlas_sampler();
        if !config.is_valid_wgpu() {
            crate::diag::warn(&format!(
                "sampler do atlas invalido {config:?}; forcando anisotropy_clamp=1"
            ));
            config.anisotropy_clamp = 1;
        }
        device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atlas-sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: Self::wgpu_filter(config.mag_filter),
            min_filter: Self::wgpu_filter(config.min_filter),
            mipmap_filter: Self::wgpu_filter(config.mipmap_filter),
            anisotropy_clamp: config.anisotropy_clamp,
            ..Default::default()
        })
    }

    /// Unico lugar que cria sampler do shadow map (Linear, comparacao).
    fn make_shadow_sampler(device: &wgpu::Device, settings: GraphicsSettings) -> wgpu::Sampler {
        let mut config: SamplerConfig = settings.shadow_sampler();
        if !config.is_valid_wgpu() {
            crate::diag::warn(&format!(
                "sampler da sombra invalido {config:?}; forcando anisotropy_clamp=1"
            ));
            config.anisotropy_clamp = 1;
        }
        device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sombra-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: Self::wgpu_filter(config.mag_filter),
            min_filter: Self::wgpu_filter(config.min_filter),
            mipmap_filter: Self::wgpu_filter(config.mipmap_filter),
            anisotropy_clamp: config.anisotropy_clamp,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        })
    }

    /// Aplica o preset gráfico na GPU: recria o shadow map na resolução
    /// nova (Leve = desligado, mantém uma textura mínima para o bind
    /// group continuar válido) e recria os samplers validados.
    fn apply_graphics_settings(&mut self, settings: GraphicsSettings) {
        // Preset novo: shadow map (resolução/distância) pode ter
        // mudado; força redesenho no próximo frame.
        self.shadow_cache.invalidate();
        if settings.shadow_resolution != self.shadow_resolution {
            self.shadow_resolution = settings.shadow_resolution;
            self.shadow_view =
                Self::make_shadow_view(&self.device, settings.shadow_resolution.max(256));
        }
        let atlas_sampler = Self::make_atlas_sampler(&self.device, settings);
        let shadow_sampler = Self::make_shadow_sampler(&self.device, settings);
        self.bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&atlas_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
        // O bind group da mão acompanha samplers/shadow novos, mas
        // continua apontando para o buffer de uniforms dela.
        self.viewmodel_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewmodel-bind"),
            layout: &self.bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.viewmodel_uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&atlas_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
    }

    fn make_depth(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("depth"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.depth_view = Self::make_depth(&self.device, width, height);
    }

    fn upload_pair(
        &self,
        vertices: &[crate::meshing::Vertex],
        indices: &[u32],
    ) -> Option<BufferPair> {
        Self::upload_pair_device(&self.device,vertices,indices,false)
    }

    fn upload_pair_device(
        device: &wgpu::Device, vertices: &[crate::meshing::Vertex], indices: &[u32], readback: bool,
    ) -> Option<BufferPair> {
        if indices.is_empty() { return None; }
        let readback_usage=if readback {wgpu::BufferUsages::COPY_SRC}else{wgpu::BufferUsages::empty()};
        let gpu_vertices: Vec<GpuVertex> = vertices.iter().map(GpuVertex::from).collect();
        let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("chunk-vertices"),
            contents: bytemuck::cast_slice(&gpu_vertices),
            usage: wgpu::BufferUsages::VERTEX | readback_usage,
        });
        let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("chunk-indices"),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX | readback_usage,
        });
        Some((vb, ib, indices.len() as u32))
    }

    /// Sobe (ou substitui) as seções de um chunk só — o resto fica
    /// intacto na GPU. Chamado com orçamento por frame (upload_budget).
    fn upload_chunk(
        &mut self,
        pos: ChunkPos,
        sections: &[Mesh],
        connectivity: [Connectivity; SECTIONS_PER_CHUNK],
    ) {
        let sections = sections
            .iter()
            .map(|mesh| SectionBuffers {
                opaque: self.upload_pair(&mesh.vertices, &mesh.indices),
                transparent: self
                    .upload_pair(&mesh.transparent_vertices, &mesh.transparent_indices),
                quads: mesh.quad_count(),
            })
            .collect();
        self.chunks.insert(pos, ChunkBuffers {
            #[cfg(feature = "experimental-mesh-sections-app")]
            ticket: None,
            sections, connectivity
        });
        self.chunk_version = self.chunk_version.wrapping_add(1);
        self.shadow_cache.invalidate();
    }

    /// Conectividade conhecida para o occlusion culling (só chunks já
    /// com mesh na GPU; o resto entra como totalmente conectado).
    fn connectivity_map(&self) -> HashMap<SectionPos, Connectivity> {
        let mut map = HashMap::with_capacity(self.chunks.len() * SECTIONS_PER_CHUNK);
        for (pos, buffers) in &self.chunks {
            for (section, conn) in buffers.connectivity.iter().enumerate() {
                map.insert(SectionPos::new(*pos, section), *conn);
            }
        }
        map
    }

    fn remove_chunk(&mut self, pos: ChunkPos) {
        if self.chunks.remove(&pos).is_some() {
            self.chunk_version = self.chunk_version.wrapping_add(1);
            self.shadow_cache.invalidate();
        }
    }

    fn clear_chunks(&mut self) {
        self.chunks.clear();
        self.chunk_version = self.chunk_version.wrapping_add(1);
        self.shadow_cache.invalidate();
    }

    /// Desenha um frame: passe de sombra do sol (se ligado), opacos e
    /// translúcidos por seção com frustum + occlusion culling, entidades
    /// e HUD. Devolve os contadores para a tela F3.
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        uniforms: &Uniforms,
        shadow_enabled: bool,
        shadow_redraw: bool,
        visible: Option<&HashSet<SectionPos>>,
        sky_color: [f32; 3],
        camera: Vec3,
        hud: &[HudVertex],
        java_hotbar: Option<(f32, usize)>,
        menu_atlas_active: bool,
        entities: &[GpuVertex],
        sky_uniforms: Option<&SkyUniforms>,
        viewmodel: &[GpuVertex],
        viewmodel_uniforms: &Uniforms,
    ) -> DrawStats {
        let mut stats = DrawStats {
            sections_total: self.chunks.len() * SECTIONS_PER_CHUNK,
            ..Default::default()
        };
        self.queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(uniforms));
        if shadow_enabled && shadow_redraw {
            self.queue.write_buffer(
                &self.shadow_uniform_buffer,
                0,
                bytemuck::bytes_of(uniforms),
            );
        }
        // A geometria da barra original não é reconstruída nem enviada
        // de novo enquanto o aspecto e o slot selecionado não mudarem.
        let backdrop = if let Some((aspect, selected)) = java_hotbar {
            let key = (aspect.to_bits(), selected);
            if !self.hud_backdrop.as_ref().is_some_and(|(_, cached, _)| *cached == key) {
                if let Some(vertices) = crate::hud::build_java_hotbar_backdrop(aspect, selected) {
                    let bytes = bytemuck::cast_slice(&vertices);
                    if !bytes.is_empty() {
                        let buffer = match self.hud_backdrop.take() {
                            Some((buffer, _, _)) if buffer.size() >= bytes.len() as u64 => buffer,
                            _ => self.device.create_buffer(&wgpu::BufferDescriptor {
                                label: Some("hud-fundo-barra-java"), size: bytes.len() as u64,
                                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                                mapped_at_creation: false,
                            }),
                        };
                        self.queue.write_buffer(&buffer, 0, bytes);
                        self.hud_backdrop = Some((buffer, key, vertices.len() as u32));
                    }
                }
            }
            self.hud_backdrop.as_ref().filter(|(_, cached, _)| *cached == key)
        } else {
            None
        };
        let hud_count = hud.len().min(HUD_CAPACITY);
        stats.hud_vertices = hud_count + backdrop.map_or(0, |(_, _, n)| *n as usize);
        if hud_count > 0 {
            self.queue.write_buffer(
                &self.hud_buffer, 0, bytemuck::cast_slice(&hud[..hud_count]),
            );
        }
        let entity_count = entities.len().min(ENTITY_CAPACITY);
        stats.entity_vertices = entity_count;
        if entity_count > 0 {
            self.queue.write_buffer(
                &self.entity_buffer,
                0,
                bytemuck::cast_slice(&entities[..entity_count]),
            );
        }
        if let Some(sky) = sky_uniforms {
            self.queue
                .write_buffer(&self.sky_uniform_buffer, 0, bytemuck::bytes_of(sky));
        }
        let viewmodel_count = viewmodel.len().min(4096);
        if viewmodel_count > 0 {
            self.queue.write_buffer(
                &self.viewmodel_buffer,
                0,
                bytemuck::cast_slice(&viewmodel[..viewmodel_count]),
            );
            // Uniforms da mão no buffer DELA, escritos junto dos
            // outros (antes do submit). Escrever isto no
            // uniform_buffer do mundo — mesmo "depois" de gravar o
            // passe do mundo no encoder — sobrescreve os uniforms do
            // mundo inteiro, porque write_buffer só executa no submit.
            self.queue.write_buffer(
                &self.viewmodel_uniform_buffer,
                0,
                bytemuck::bytes_of(viewmodel_uniforms),
            );
        }
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return stats;
            }
            Err(e) => {
                crate::diag::warn(&format!("erro de surface ao pegar o frame: {e}"));
                return stats;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });

        let frustum = Frustum::from_view_proj(uniforms.mvp);

        // 0) Shadow map do sol: só profundidade dos opacos dentro do
        // frustum da luz (quem projeta pode estar fora da tela). Só
        // redesenha quando o ShadowCache pede — nos outros frames o
        // mapa anterior continua válido e é amostrado com a mesma
        // matriz (uniforms.light_mvp já vem do cache).
        if shadow_enabled && shadow_redraw && self.shadow_resolution > 0 {
            let light_frustum = Frustum::from_view_proj(uniforms.light_mvp);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sombra-sol"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.shadow_bind_group, &[]);
            // Casters do mais perto do sol para o mais longe: o depth
            // test descarta cedo o que está atrás (copa de floresta
            // vista do sol tem overdraw enorme em ordem qualquer).
            let sun = Vec3::new(uniforms.sun_dir[0], uniforms.sun_dir[1], uniforms.sun_dir[2]);
            let mut casters: Vec<(f32, &BufferPair)> = Vec::new();
            for (pos, buffers) in self.chunks.iter() {
                for (section, sec) in buffers.sections.iter().enumerate() {
                    let Some(pair) = &sec.opaque else { continue };
                    let (min, max) = SectionPos::new(*pos, section).bounds();
                    if !light_frustum.intersects_aabb(Aabb { min, max }) {
                        continue;
                    }
                    let center = Vec3::new(
                        (min.x + max.x) / 2.0,
                        (min.y + max.y) / 2.0,
                        (min.z + max.z) / 2.0,
                    );
                    casters.push((center.dot(sun), pair));
                }
            }
            casters.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            for (_, (vb, ib, count)) in casters {
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..*count, 0, 0..1);
                stats.shadow_sections += 1;
                stats.shadow_quads += (*count / 6) as usize;
            }
        }

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: sky_color[0] as f64,
                            g: sky_color[1] as f64,
                            b: sky_color[2] as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);

            // 1) Opacos por seção, do mais perto para o mais longe da
            // câmera: em ordem qualquer (HashMap) a copa distante
            // desenhava primeiro e a perto redesenhava por cima —
            // overdraw cheio de fragmento com PCF/textura. Perto
            // primeiro, o depth test descarta o escondido cedo.
            pass.set_pipeline(&self.pipeline);
            let sections = self.chunks.iter().flat_map(|(&pos, buffers)| {
                buffers.sections.iter().enumerate().map(move |(section, sec)| {
                    (pos, section, sec.quads, sec.opaque.as_ref(), sec.transparent.as_ref())
                })
            });
            let (mut opaque, mut transparent) = collect_world_draw_lists(sections, camera,
                |sp, bounds| visible.is_none_or(|set| set.contains(&sp)) && frustum.intersects_aabb(bounds));
            opaque.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let mut drawn_chunks: HashSet<ChunkPos> = HashSet::new();
            for (_, pos, (vb, ib, count)) in opaque {
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..*count, 0, 0..1);
                stats.sections_drawn += 1;
                stats.quads_drawn += (*count / 6) as usize;
                drawn_chunks.insert(pos);
            }
            stats.chunks_drawn = drawn_chunks.len();

            // 1b) Itens dropados: cubinhos com o mesmo pipeline do mundo.
            if entity_count > 0 {
                pass.set_vertex_buffer(0, self.entity_buffer.slice(..));
                pass.draw(0..entity_count as u32, 0..1);
            }

            // 1c) Céu depois dos opacos (LessEqual em z=1: só onde não
            // há mundo) e antes dos translúcidos, para a água/vidro
            // misturarem por cima do céu. O fbm das nuvens só roda nos
            // pixels de céu visível, não na tela inteira.
            if sky_uniforms.is_some() {
                pass.set_pipeline(&self.sky_pipeline);
                pass.set_bind_group(0, &self.sky_bind_group, &[]);
                pass.draw(0..3, 0..1);
                pass.set_bind_group(0, &self.bind_group, &[]);
            }

            // 2) Translúcidos por seção, do mais longe para o mais perto
            //    (ordenação por seção; dentro dela ainda não ordena).
            transparent.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            pass.set_pipeline(&self.transparent_pipeline);
            for (_, (vb, ib, count)) in transparent {
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..*count, 0, 0..1);
                stats.quads_drawn += (*count / 6) as usize;
            }

        }
        // 3) Mão/item em primeira pessoa: passe próprio com depth
        // limpo (não entra na parede) e uniforms próprios (câmera na
        // origem), no buffer/bind group dela — nunca no do mundo.
        if viewmodel_count > 0 {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("viewmodel"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.viewmodel_bind_group, &[]);
            pass.set_vertex_buffer(0, self.viewmodel_buffer.slice(..));
            pass.draw(0..viewmodel_count as u32, 0..1);
        }
        // 4) HUD por cima de tudo.
        if hud_count > 0 || backdrop.is_some() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hud"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.hud_pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            if let Some((buffer, _, count)) = backdrop {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..*count, 0..1);
            }
            if hud_count > 0 {
                if menu_atlas_active {
                    if let Some((pipeline,group))=&self.menu_icon_pipeline {
                        pass.set_pipeline(pipeline);
                        pass.set_bind_group(0,group,&[]);
                    }
                }
                pass.set_vertex_buffer(0, self.hud_buffer.slice(..));
                pass.draw(0..hud_count as u32, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
        frame.present();
        self.frames_presented += 1;
        if self.frames_presented == 1 {
            crate::diag::info(
                "gpu: primeiro frame apresentado (a janela desenhou de verdade)",
            );
            crate::diag::set_stage("jogando: tela inicial desenhada");
        }
        stats
    }
}

// ---- aplicação ----

struct App {
    gfx: Option<Gfx>,
    /// Erro fatal de inicializacao (janela/GPU) para o main mostrar de
    /// forma amigavel em vez de a janela fechar calada.
    startup_error: Option<String>,
    config: Config,
    world: World,
    /// Seed base do save (a de cada dimensão é derivada dela).
    base_seed: u64,
    fishing: crate::fishing::Fishing,
    fish_acc: f32,
    fishing_use_elapsed: Option<f32>,
    /// Dimensões inativas inteiras (mundo + entidades de cada uma),
    /// trocadas com a ativa ao viajar (portal de obsidiana, portal
    /// final, portal de saída ou morte fora do principal).
    inactive: Vec<DimensionState>,
    portal_travel: PortalTravel,
    streamer: ChunkStreamer,
    player: Player,
    /// Survival completo: modo, vida/fome e inventário (hotbar = slots 0..9).
    survival: SurvivalState,
    nausea_camera: crate::nausea_view::NauseaView,
    track_phantom_rest: bool,
    phantom_qa: Option<Box<phantom_qa::Encounter>>,
    #[cfg(feature = "qa-cat-arena")]
    cat_qa: Option<crate::cat_qa::Cat>,
    #[cfg(all(feature = "qa-cat-arena", test))]
    cat_test_scope: Option<(std::path::PathBuf, bool)>,
    phantom_clock_trial: Option<phantom_qa::ClockTrial>,
    phantom_timing: Option<phantom_qa::TimingTrial>,
    phantom_timing_opt_in: bool,
    items: ItemRegistry,
    recipes: Vec<Recipe>,
    breaking: Breaking,
    drops: Vec<DroppedItem>,
    entity_scratch: Vec<GpuVertex>,
    falling: crate::falling_blocks::FallingRuntime,
    boats: crate::boat::BoatFleet,
    carts: crate::minecart::CartFleet,
    horses: crate::horse::HorseFleet,
    campfires: crate::campfire::Campfires,
    campfire_view: campfires_ui::CampfireView,
    cod: crate::cod::CodFleet,
    snapshot_legacy: bool,
    relight_legacy_mesh: bool,
    snapshot_probe: Option<Box<snapshot_probe::Probe>>,
    terrain_probe: Option<Box<terrain_probe::Probe>>,
    orbs: Vec<XpOrb>,
    stone_plates: crate::pressure_plate::StonePlates,
    stone_plate_acc: f32,
    mobs: Vec<Mob>,
    farm_clock: u64,
    egg_nonce: u64,
    farm_acc: f32,
    farm_active: bool,
    spawner: Spawner,
    /// Ecossistema (chave de desenvolvimento TECHCRAFT_ECOSSISTEMA=1):
    /// cliente do trabalhador ecológico; None = desligado (v9).
    eco: Option<ClienteEco>,
    /// Projeção visível dos registros ecológicos (materialização).
    eco_projecao: Projecao,
    /// Snapshot ecológico guardado mesmo com a chave desligada, para
    /// salvar sem apagar o estado de um mundo v17.
    eco_texto: Option<String>,
    /// Versão do save carregado (backup antes da 1ª gravação v17).
    eco_versao_carregada: u32,
    eco_timer: f32,
    eco_hora_anterior: f32,
    furnaces: HashMap<IVec3, FurnaceState>,
    furnace_clock: FurnaceClock,
    chests: HashMap<IVec3, ChestState>,
    enchanting: HashMap<IVec3, EnchantingState>,
    anvils: HashMap<IVec3, AnvilState>,
    /// Suportes de poções da dimensão ativa (preparam com a tela fechada).
    brewing: HashMap<IVec3, BrewingStandState>,
    fluids: FluidSystem,
    redstone: Redstone,
    /// Tech unificada da dimensão ativa (máquinas/conduítes).
    tech: TechState,
    /// Vilas já materializadas na dimensão ativa (sem duplicar aldeão).
    village: VillageState,
    /// Progressão final da dimensão ativa (chefe/cristais/projéteis).
    endgame: EndgameState,
    /// Baús de estrutura já entregues na dimensão ativa.
    structures: StructureState,
    /// Chefe wither vivo na dimensão ativa (um por dimensão).
    wither: Option<WitherBoss>,
    /// Faróis colocados na dimensão ativa e efeito escolhido.
    beacons: HashMap<IVec3, BeaconState>,
    beacon_timer: f32,
    elytra_wear_timer: f32,
    jump_was_down: bool,
    /// Toque duplo de espaço: alterna o voo no criativo (keys.rs).
    jump_double_tap: DoubleTap,
    /// Clima global da dimensão principal (chuva/tempestade/neve).
    weather: Weather,
    /// Campo ambiental v11: ambiente suavizado no jogador, relógio do
    /// mundo (ms), superfícies molhadas/neve e mistura de abrigo.
    amb_env: crate::ambience::Ambiente,
    amb_suavizado: crate::ambience::Suavizado,
    amb_ms: u64,
    amb_timer: f32,
    amb_superficies: crate::ambience::Superficies,
    amb_mistura: crate::ambience::MisturaAbrigo,
    /// Âncoras de copa reais (blocos de folhas) ao redor do jogador,
    /// varridas a 4 Hz no amb_tick: folha/pólen/vaga-lume nascem
    /// nelas, nunca em céu aberto (correção pós-v12).
    amb_copas: Vec<[i32; 3]>,
    /// Relógio da varredura de caldeirões na chuva.
    cauldron_timer: f32,
    /// Posição do último raio (para desenhar o clarão/bolt).
    lightning_pos: Option<Vec3>,
    /// Contador para teleporte da fruta do coro (seed determinística).
    chorus_counter: u64,
    /// Relógio da ativação de vila (não é por frame).
    village_timer: f32,
    farm_rng: FarmRng,
    farm_timer: f32,
    attack_cooldown: f32,
    frame_attack_locked: bool,
    frame_support_timer: f32,
    /// Animação da mão/item em primeira pessoa (balanço, golpe, pouso).
    viewmodel: ViewmodelAnim,
    /// Partículas (quebrar/colocar/pousar/correr/golpe), teto do preset.
    particles: ParticleSystem,
    particle_step_timer: f32,
    prev_selected_slot: usize,
    mouse_left: bool,
    egg_attack_locked: bool,
    egg_teleport_nonce: u64,
    mouse_right: bool,
    bow_draw: crate::bow::BowDraw,
    eating: crate::eating::EatingUse,
    shield: crate::shield::ShieldUse,
    place_timer: f32,
    break_cooldown: f32,
    /// Tela aberta: inventário (2x2), bancada (3x3) ou fornalha.
    ui_open: bool,
    sign_edit:Option<crate::sign::EditSign>,
    sign_cache:std::cell::RefCell<HashMap<IVec3,(Dimension,crate::block::BlockId,crate::sign::SignText,Vec<(usize,[f32;2])>)>>,
    sign_support_timer:f32,
    /// Posição da fornalha aberta, se a tela atual for dela.
    furnace_open: Option<IVec3>,
    /// Posição do baú aberto, se a tela atual for dele.
    chest_open: Option<IVec3>,
    enchant_open: Option<IVec3>,
    anvil_open: Option<IVec3>,
    brewing_open: Option<IVec3>,
    /// Bebendo uma poção: (slot, item, segundos restantes).
    drink: Option<(usize, crate::item::ItemId, f32)>,
    /// Posição da máquina tech aberta, se a tela atual for dela.
    machine_open: Option<IVec3>,
    /// Terminal digital aberto + texto de busca digitado nele.
    terminal_open: Option<IVec3>,
    terminal_search: String,
    /// Rolagem da lista do terminal (roda do mouse/setas).
    terminal_scroll: TerminalScroll,
    /// CPU de crafting aberta + grade de padrão da sessão.
    cpu_open: Option<IVec3>,
    cpu_grid: [Option<ItemStack>; 9],
    /// Aldeão com a tela de comércio aberta (id estável), se houver.
    trade_open: Option<u64>,
    /// Busca/página do inventário criativo (grade de todos os itens).
    creative_search: String,
    creative_search_focused: bool,
    creative_page: usize,
    creative_personal: bool,
    creative_tab: crate::hud::CreativeTab,
    creative_results: Option<(crate::hud::CreativeTab,String,Arc<[CreativeOffer]>)>,
    craft_grid: CraftingGrid,
    recipe_book: crate::crafting::book::BookSession,
    recipe_discovery: crate::vanilla_data::recipe_discovery::DiscoverySession,
    advancement_scope:Option<std::path::PathBuf>,
    advancement_session:Option<crate::advancement_qa::Session>,
    advancement_toasts:crate::hud::recipe_book::AdvancementToasts,
    advancement_screen:Option<crate::hud::advancement_screen::Screen>,
    #[cfg(test)]
    advancement_fixture:Option<crate::advancement::Catalog>,
    #[cfg(test)]
    advancement_recipe_fixture:Option<crate::vanilla_data::VanillaData>,
    recipe_notice: Option<Instant>,
    cursor_stack: Option<ItemStack>,
    mouse_ndc: (f32, f32),
    spawn: Vec3,
    /// Spawn original do mundo (respawn volta para cá se a cama sumir).
    world_spawn: Vec3,
    /// Calculada apenas quando alguma bússola está no HUD/mão.
    compass_frame: std::cell::Cell<Option<u8>>,
    compass_time: f64,
    /// Maior Y desde que saiu do chão (dano de queda ao pousar).
    fall_peak_y: f32,
    was_on_ground: bool,
    day: DayCycle,
    keys: HashSet<KeyCode>,
    grabbed: bool,
    hotbar_scroll_remainder: f64,
    mesh_queue: VecDeque<ChunkPos>,
    mesh_queued: HashSet<ChunkPos>,
    /// Versão desejada da mesh de cada chunk: edição nova sobe a versão
    /// e resultado de thread com versão velha é descartado.
    mesh_version: HashMap<ChunkPos, u64>,
    // Sequência da sessão, não do residente: descarregar e voltar ao
    // mesmo ChunkPos não pode reciclar o número de trabalho anterior.
    mesh_next_seq: u64,
    /// Época do streaming: sobe em toda troca de dimensão/load para
    /// descartar geração/mesh em voo da dimensão anterior.
    stream_epoch: u64,
    /// Resultados de meshing prontos esperando orçamento de upload.
    mesh_ready: VecDeque<MeshJobResult>,
    #[cfg(feature = "experimental-mesh-sections-app")]
    mesh_partial: Option<mesh_partial::State>,
    #[cfg(feature = "experimental-mesh-sections-app")]
    mesh_ab_probe: Option<mesh_ab::Probe>,
    /// Threads de geração e de meshing de chunks.
    generation: GenerationPool,
    city_profile: Option<save::end_city_profile::CityProfile>,
    city_banners: city_banner::BannerScene,
    shulker_session: Option<save::shulker_box_profile::QaSession>,
    shulker_box_open: Option<IVec3>,
    hopper_qa_open: Option<IVec3>,
    horse_equipment_open: Option<crate::horse::HorseId>,
    ender_chest_open: Option<IVec3>,
    meshing: MeshPool,
    /// Escalonador das filas de streaming (inserir/upload/snapshot).
    stream_scheduler: StreamScheduler,
    /// Tela de debug F3 aberta.
    debug_open: bool,
    debug_overlay: DebugOverlayCache,
    survival_hud_cache: crate::hud::SurvivalHudCache,
    effect_overlay_cache:crate::hud::effect_overlay::EffectOverlayCache,
    /// Página atual da paleta do criativo (0 construção, 1 tech; tecla V).
    palette_page: usize,
    fps_meter: FpsMeter,
    /// Cache da BFS de occlusion (ver occlusion::VisibleCache).
    visible_cache: VisibleCache,
    /// Tempos de CPU por etapa do frame, para o F3.
    cpu_stages: CpuStages,
    f3_locations: std::cell::RefCell<crate::perf::F3SpatialCache>,
    player_column: crate::biome::PlayerColumnCache,
    /// Áudio procedural (silencioso sem feature/dispositivo).
    audio: AudioEngine,
    /// Vida do frame anterior: queda de vida vira som de dano.
    audio_prev_health: f32,
    audio_step_acc: f32,
    swim_audio: crate::swim_audio::SwimAudio,
    audio_ambient_timer: f32,
    audio_mob_timer: f32,
    audio_machine_timer: f32,
    audio_boss_timer: f32,
    audio_dig_timer: f32,
    last_draw: DrawStats,
    last_frame: Instant,
    start: Instant,
    // --- casca do jogo (título/mundos/pausa/configurações) ---
    screen: ShellScreen,
    settings: Settings,
    worlds: Vec<WorldEntry>,
    world_selected: usize,
    worlds_scroll: usize,
    current_world: Option<WorldEntry>,
    menu_nav: MenuNav,
    create_name: String,
    create_seed: String,
    create_mode: GameMode,
    create_focus: usize,
    settings_selected: usize,
    settings_from_pause: bool,
    /// Estado de tela cheia já aplicado na janela (`None` = janela
    /// ainda não existe). Evita reaplicar a cada ajuste de
    /// configuração; F11/linha TELA CHEIA mudam `settings` e a
    /// aplicação só chama o winit quando o estado difere.
    fullscreen_applied: Option<bool>,
    confirm_delete: bool,
    error_title: String,
    error_message: String,
    error_return: ShellScreen,
    death_message: String,
    loading: Option<LoadingState>,
    /// Atualizador automático: caixa de entrada coletada TODO frame
    /// no RedrawRequested, em qualquer tela (na tela inicial também —
    /// coletar só jogando foi o bug do botão invisível, 2026-12-12).
    updater: crate::updater::UpdateInbox,
}

impl App {
    fn new() -> Self {
        let mut app = Self::build(|| AudioEngine::new(std::path::PathBuf::from("audio.cfg")));
        // Título primeiro: migra save antigo, carrega configurações e
        // lista mundos. O mundo gerado vira o panorama de fundo.
        #[cfg(feature = "experimental-mesh-sections-app")]
        if std::env::var_os("TECHCRAFT_MALHA_PARCIAL").as_deref()==Some(std::ffi::OsStr::new("1")) {
            app.enable_partial_meshing();
            crate::diag::info("Ensaio explícito: malha parcial por seção");
        }
        app.init_shell();
        app
    }

    // A construção de estado pode ser exercitada sem ler saves,
    // inicializar serviço de atualização ou criar janela nos testes.
    fn build(make_audio: impl FnOnce() -> AudioEngine) -> Self {
        crate::diag::set_stage("app: gerando mundo do panorama e estado inicial");
        let config = Config::default();
        let mut world = World::new(SEED);
        let mut streamer = ChunkStreamer::new(StreamConfig {
            radius: config.radius,
            unload_margin: 1,
            load_budget: config.load_budget,
        });
        // Spawn seguro da geografia (terra firme, fora de rio/mar);
        // área dele de uma vez, resto do raio pelo streaming.
        let (spawn_x, spawn_z) = crate::geography::find_spawn(SEED);
        let primed = streamer.prime(
            &mut world,
            ChunkPos::from_world(spawn_x, spawn_z),
            2,
        );
        let spawn_y =
            crate::generation::terrain_height(SEED, spawn_x, spawn_z) as f32 + 1.0;
        let spawn = Vec3::new(spawn_x as f32 + 0.5, spawn_y, spawn_z as f32 + 0.5);
        let mut app = Self {
            gfx: None,
            startup_error: None,
            config,
            world,
            base_seed: SEED,
            fishing: crate::fishing::Fishing::new(SEED),
            fish_acc: 0.0,
            fishing_use_elapsed: None,
            inactive: vec![
                DimensionState::new(SEED, Dimension::Infernal),
                DimensionState::new(SEED, Dimension::Final),
            ],
            portal_travel: PortalTravel::default(),
            streamer,
            player: Player::new(spawn),
            survival: SurvivalState::new(),
            nausea_camera: Default::default(),
            track_phantom_rest: std::env::var("TECHCRAFT_QA_INSONIA").as_deref()==Ok("1"),
            phantom_qa: None,
            #[cfg(feature = "qa-cat-arena")]
            cat_qa: None,
            #[cfg(all(feature = "qa-cat-arena", test))]
            cat_test_scope: None,
            phantom_clock_trial: None,
            phantom_timing: None,
            phantom_timing_opt_in: std::env::var_os(phantom_qa::TIMING_ENV).is_some_and(|v| v == "1"),
            items: ItemRegistry::new(),
            // Bake dos dados vanilla na abertura (antes do 1º
            // frame): receitas mescladas próprias + vanilla; sem
            // arquivo, só as próprias. Loot/tags idem via global().
            recipes: match crate::vanilla_data::global() {
                Some(data) => data.merged_recipes(),
                None => recipes(),
            },
            breaking: Breaking::default(),
            drops: Vec::new(),
            entity_scratch: Vec::new(),
            falling: crate::falling_blocks::FallingRuntime::default(),
            boats: crate::boat::BoatFleet::default(),
            carts: crate::minecart::CartFleet::default(),
            horses: crate::horse::HorseFleet::new(SEED),
            campfires: crate::campfire::Campfires::default(),
            campfire_view: campfires_ui::CampfireView::default(),
            cod: crate::cod::CodFleet::default(),
            snapshot_legacy: std::env::var("TECHCRAFT_SNAPSHOT_ANTIGO").as_deref() == Ok("1"),
            relight_legacy_mesh: std::env::var("TECHCRAFT_MALHA_LUZ_ANTIGA").as_deref() == Ok("1"),
            terrain_probe: terrain_probe::Mode::from_env().map(|mode| Box::new(terrain_probe::Probe::new(mode))),
            snapshot_probe: (std::env::var("TECHCRAFT_MEDIR_SNAPSHOT").as_deref() == Ok("1")).then(|| {
                let light = match std::env::var("TECHCRAFT_MALHA_LUZ_ANTIGA").as_deref() {
                    Ok("1") => Some(true), Ok("0") => Some(false), _ => None,
                };
                Box::new(snapshot_probe::Probe::new(light))
            }),
            orbs: Vec::new(),
            stone_plates: crate::pressure_plate::StonePlates::default(),
            stone_plate_acc: 0.0,
            mobs: Vec::new(),
            farm_clock: 0,
            egg_nonce: 0,
            farm_acc: 0.0,
            farm_active: false,
            spawner: Spawner::new(SEED),
            eco: None,
            eco_projecao: Projecao::new(),
            eco_texto: None,
            eco_versao_carregada: 0,
            eco_timer: 0.0,
            eco_hora_anterior: 0.08,
            furnaces: HashMap::new(),
            furnace_clock: FurnaceClock::default(),
            chests: HashMap::new(),
            enchanting: HashMap::new(),
            anvils: HashMap::new(),
            brewing: HashMap::new(),
            fluids: FluidSystem::new(),
            redstone: Redstone::new(),
            tech: TechState::new(),
            village: VillageState::default(),
            endgame: EndgameState::default(),
            structures: StructureState::default(),
            wither: None,
            beacons: HashMap::new(),
            beacon_timer: 0.0,
            elytra_wear_timer: 0.0,
            jump_was_down: false,
            jump_double_tap: DoubleTap::new(),
            weather: Weather::new(SEED),
            amb_env: crate::ambience::Ambiente::default(),
            amb_suavizado: crate::ambience::Suavizado::default(),
            amb_ms: 0,
            amb_timer: 0.0,
            amb_superficies: crate::ambience::Superficies::novo(),
            amb_mistura: crate::ambience::MisturaAbrigo::default(),
            amb_copas: Vec::new(),
            cauldron_timer: 0.0,
            lightning_pos: None,
            chorus_counter: 0,
            village_timer: 0.0,
            farm_rng: FarmRng::new(SEED),
            farm_timer: 0.0,
            attack_cooldown: 0.0,
            frame_attack_locked:false,
            frame_support_timer:0.0,
            viewmodel: ViewmodelAnim::new(),
            particles: ParticleSystem::new(
                GraphicsPreset::default().settings().particle_cap,
                0xDA71_D202_6121_2001,
            ),
            particle_step_timer: 0.0,
            prev_selected_slot: 0,
            mouse_left: false,
            egg_attack_locked: false,
            egg_teleport_nonce: 0,
            mouse_right: false,
            bow_draw: crate::bow::BowDraw::default(),
            eating: crate::eating::EatingUse::default(),
            shield: crate::shield::ShieldUse::default(),
            place_timer: 0.0,
            break_cooldown: 0.0,
            ui_open: false,
            sign_edit:None,sign_cache:Default::default(),sign_support_timer:0.,
            furnace_open: None,
            chest_open: None,
            enchant_open: None,
            anvil_open: None,
            brewing_open: None,
            drink: None,
            machine_open: None,
            terminal_open: None,
            terminal_search: String::new(),
            terminal_scroll: TerminalScroll::new(),
            cpu_open: None,
            cpu_grid: [None; 9],
            trade_open: None,
            creative_search: String::new(),
            creative_search_focused: false,
            creative_page: 0,
            creative_personal: false,
            creative_tab: Default::default(),
            creative_results: None,
            craft_grid: CraftingGrid::new(2, 2),
            recipe_book: Default::default(),
            recipe_discovery: Default::default(),
            advancement_scope:std::env::var_os(crate::advancement_qa::ROOT_ENV).map(std::path::PathBuf::from),
            advancement_session:None,
            advancement_toasts:Default::default(),
            advancement_screen:None,
            #[cfg(test)]
            advancement_fixture:None,
            #[cfg(test)]
            advancement_recipe_fixture:None,
            recipe_notice: None,
            cursor_stack: None,
            mouse_ndc: (0.0, 0.0),
            spawn,
            world_spawn: spawn,
            compass_frame: std::cell::Cell::new(None),
            compass_time: 0.0,
            fall_peak_y: spawn_y,
            was_on_ground: false,
            day: DayCycle { day_length_secs: config.day_length_secs, ..DayCycle::default() },
            keys: HashSet::new(),
            grabbed: false,
            hotbar_scroll_remainder: 0.0,
            mesh_queue: VecDeque::new(),
            mesh_queued: HashSet::new(),
            mesh_version: HashMap::new(),
            mesh_next_seq: 0,
            stream_epoch: 0,
            mesh_ready: VecDeque::new(),
            #[cfg(feature = "experimental-mesh-sections-app")]
            mesh_partial: None,
            #[cfg(feature = "experimental-mesh-sections-app")]
            mesh_ab_probe: None,
            // 3 + 3 threads no Ryzen 5600H (6 núcleos/12 threads):
            // sobra folga para a thread principal e o SO.
            generation: GenerationPool::new(3),
            city_profile: None,
            city_banners: city_banner::BannerScene::default(),
            shulker_session: None,
            shulker_box_open: None,
            hopper_qa_open: None,
            horse_equipment_open: None,
            ender_chest_open: None,
            meshing: MeshPool::new(3),
            stream_scheduler: StreamScheduler::new(),
            debug_open: false,
            debug_overlay: DebugOverlayCache::default(),
            survival_hud_cache: Default::default(),
            effect_overlay_cache:Default::default(),
            palette_page: 0,
            fps_meter: FpsMeter::default(),
            visible_cache: VisibleCache::default(),
            cpu_stages: CpuStages::default(),
            f3_locations: Default::default(),
            player_column: Default::default(),
            audio: make_audio(),
            audio_prev_health: 20.0,
            audio_step_acc: 0.0,
            swim_audio: crate::swim_audio::SwimAudio::default(),
            audio_ambient_timer: 6.0,
            audio_mob_timer: 4.0,
            audio_machine_timer: 1.0,
            audio_boss_timer: 8.0,
            audio_dig_timer: 0.0,
            last_draw: DrawStats::default(),
            last_frame: Instant::now(),
            start: Instant::now(),
            screen: ShellScreen::Title,
            settings: Settings::default(),
            worlds: Vec::new(),
            world_selected: 0,
            worlds_scroll: 0,
            current_world: None,
            menu_nav: MenuNav::new(4),
            create_name: String::new(),
            create_seed: String::new(),
            create_mode: GameMode::Survival,
            create_focus: 0,
            settings_selected: 0,
            settings_from_pause: false,
            fullscreen_applied: None,
            confirm_delete: false,
            error_title: String::new(),
            error_message: String::new(),
            error_return: ShellScreen::Title,
            death_message: String::new(),
            loading: None,
            updater: crate::updater::UpdateInbox::default(),
        };
        for pos in primed {
            app.queue_mesh(pos);
        }
        app
    }

    /// Pede remesh de um chunk: sobe a versão desejada (invalidando
    /// qualquer trabalho em voo dele) e entra na fila se ainda não está.
    /// O snapshot só é copiado na hora de enviar para a thread, então
    /// edições seguidas no mesmo frame viram um trabalho só.
    fn queue_mesh(&mut self, pos: ChunkPos) {
        if !self.streamer.is_active(pos) {
            return;
        }
        self.mesh_next_seq += 1;
        self.mesh_version.insert(pos, self.mesh_next_seq);
        #[cfg(feature = "experimental-mesh-sections-app")]
        if let Some(state)=&mut self.mesh_partial {
            state.gate.track_request(pos,self.stream_epoch,self.mesh_next_seq);
        }
        if self.mesh_queued.insert(pos) {
            self.mesh_queue.push_back(pos);
        }
    }

    /// Remesh localizado: chunk editado + vizinhos. Os vizinhos entram
    /// sempre (não só na borda) porque a luz da edição atravessa a
    /// fronteira e muda o brilho das faces do outro lado.
    fn queue_affected(&mut self, block: crate::math::IVec3) {
        for pos in affected_chunks(block) {
            self.queue_chunk_and_neighbors(pos);
        }
    }

    /// Uma copa afeta muitos voxels mas invalida cada malha uma só vez.
    fn queue_affected_many(&mut self, changed: &[IVec3]) {
        match changed {
            [] => return,
            [only] => return self.queue_affected(*only),
            _ => {}
        }
        let mut queued = HashSet::new();
        for &pos in changed {
            for chunk in affected_chunks(pos) {
                for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let target = chunk.offset(dx, dz);
                    if queued.insert(target) {
                        self.queue_mesh(target);
                    }
                }
            }
        }
    }

    /// Alteração de contato vai antes da fila de redstone deste frame.
    fn flush_cart_detectors(&mut self) {
        let events = self.carts.take_detector_events();
        if events.is_empty() { return; }
        let changed = self.redstone.apply_detector_contacts(&mut self.world, events);
        self.queue_affected_many(&changed);
    }

    fn plan_streaming(&mut self) {
        let center = ChunkPos::from_world(
            self.player.pos.x.floor() as i32,
            self.player.pos.z.floor() as i32,
        );
        // Foco à frente: ~2 s de voo na direção atual (teto de 4 chunks).
        let ahead = Vec3::new(
            self.player.pos.x + (self.player.vel.x * 2.0).clamp(-64.0, 64.0),
            0.0,
            self.player.pos.z + (self.player.vel.z * 2.0).clamp(-64.0, 64.0),
        );
        self.streamer.set_focus(ChunkPos::from_world(
            ahead.x.floor() as i32,
            ahead.z.floor() as i32,
        ));
        // Pede geração às threads até o teto de trabalhos em voo; a
        // thread principal nunca gera chunk (só o prime do spawn/save).
        let room = self.config.load_budget.saturating_sub(self.generation.in_flight());
        let plan = self.streamer.plan(&mut self.world, center, room);
        if !plan.unloaded.is_empty() {
            let changes = self.stone_plates.release_where(&mut self.world,&mut self.redstone,
                |p,_| !self.streamer.is_active(ChunkPos::from_world(p.x,p.z)));
            self.queue_affected_many(&changes);
        }
        let mut prune_mesh_queue = false;
        for pos in plan.unloaded {
            self.falling.unloaded(pos);
            self.fluids.cancel_reopened_chunk_interior(pos);
            self.campfire_view.unload(pos);
            self.cod.unload_chunk(pos);
            self.carts.refresh_detector_chunk(&self.world, pos);
            self.flush_cart_detectors();
            self.redstone.revalidate_powered_rails(&self.world, pos);
            if let Some(gfx) = &mut self.gfx {
                gfx.remove_chunk(pos);
            }
            prune_mesh_queue |= self.mesh_queued.remove(&pos);
            self.mesh_version.remove(&pos);
            #[cfg(feature = "experimental-mesh-sections-app")]
            if let Some(state)=&mut self.mesh_partial { state.gate.leave(pos); }
        }
        if prune_mesh_queue {
            // Remova os pedidos cancelados antes que a posição possa
            // voltar à fila. Uma passada preserva a ordem dos ativos;
            // sem desligamento, não percorremos a fila aqui.
            self.mesh_queue.retain(|pos| self.mesh_queued.contains(pos));
        }
        for pos in plan.load_requests {
            self.generation.submit_dimension(self.world.dimension, self.world.seed, pos);
        }
        for pos in plan.loaded {
            self.check_chorus_support_on_arrival(pos);
            self.falling.loaded(&self.world, pos);
            if self.shulker_session.is_some() {
                self.redstone.revalidate_powered_rails(&self.world,pos);
            }
            if self.screen == ShellScreen::Playing
                && self.fluids.notify_reopened_chunk_interior(&self.world, pos)
            {
                self.fluids.notify_primed_chunk_border(&self.world, pos);
            }
            self.queue_chunk_and_neighbors(pos);
        }
    }

    /// Insere chunks prontos: primeira unidade garantida se a fila é
    /// elegível; extras só dentro do orçamento total sem furar a
    /// reserva de upload/snapshot. Custo real de cada inserção
    /// (relight indivisível) é medido e reportado ao orçamento.
    fn insert_ready(&mut self, budget: &mut FrameBudget) -> usize {
        let mut inserted = 0;
        let mut discarded = 0;
        while inserted < self.config.insert_budget && budget.allow(StreamQueue::Insert) {
            let Some((dimension, seed, chunk)) = self.generation.try_recv() else { break };
            if dimension != self.world.dimension || seed != self.world.seed {
                discarded += 1;
                if discarded > 8 { break; }
                continue; // gerado para a dimensão anterior: descarta
            }
            let pos = chunk.pos;
            if self.streamer.complete_load(pos) {
                let t = Instant::now();
                // Um gateway pode ter preparado o terreno enquanto a
                // geração assíncrona estava em voo. Preserve o residente.
                self.world.insert_generated_chunk(chunk);
                self.check_chorus_support_on_arrival(pos);
                if let Some(profile)=&self.city_profile {
                    profile.accept_sentries(pos,&self.world,&mut self.endgame);
                }
                self.falling.loaded(&self.world,pos);
                self.horses.spawn_chunk(&self.world, pos);
                self.campfire_view.load(&self.world,pos);
                self.cod.spawn_chunk(&self.world,pos);
                // Fluido congelado na fronteira retoma ao carregar.
                self.fluids.notify_chunk_border(&self.world, pos);
                self.carts.refresh_detector_chunk(&self.world, pos);
                self.flush_cart_detectors();
                self.redstone.revalidate_detector_chunk(&self.world, pos);
                self.redstone.revalidate_powered_rails(&self.world, pos);
                budget.spend(StreamQueue::Insert, t.elapsed().as_secs_f32() * 1000.0);
                self.queue_chunk_and_neighbors(pos);
                inserted += 1;
            } else {
                discarded += 1;
                if discarded > 8 { break; }
            }
            // Pedido cancelado (jogador foi embora): descarta o chunk.
        }
        inserted
    }

    fn queue_chunk_and_neighbors(&mut self, pos: ChunkPos) {
        // O chunk e os vizinhos: face, AO e luz da borda deles mudam
        // quando um vizinho aparece.
        self.queue_mesh(pos);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            self.queue_mesh(pos.offset(dx, dz));
        }
    }

    /// Meshing assíncrono em três tempos, todos com orçamento:
    /// 1. coleta resultados prontos (descarta versão obsoleta/inativo);
    /// 2. sobe para a GPU até `upload_budget` chunks neste frame;
    /// 3. envia trabalhos novos às threads até o teto em voo do preset,
    ///    copiando o snapshot (com borda) na thread principal.
    fn collect_mesh_results(&mut self) {
        while let Some(result) = self.meshing.try_recv() {
            let current = self.mesh_version.get(&result.pos).copied().unwrap_or(0);
            if result.epoch == self.stream_epoch
                && result.seq == current
                && self.streamer.is_active(result.pos)
            {
                self.mesh_ready.push_back(result);
            }
            // Obsoleto (editado de novo ou descarregado): descarta; a
            // versão nova já está na fila e gera um trabalho fresco.
        }
    }

    fn upload_ready(&mut self, budget: &mut FrameBudget) -> usize {
        self.upload_ready_impl(budget,
            #[cfg(feature = "experimental-mesh-sections-app")]
            Self::upload_partial_result,
        )
    }

    fn upload_ready_impl(&mut self,budget:&mut FrameBudget,
        #[cfg(feature = "experimental-mesh-sections-app")]
        mut partial_upload:impl FnMut(&mut Self,crate::jobs::PartialResult)->crate::mesh_publication_probe::Outcome,
    )->usize {
        let mut uploaded = 0;
        let mut upload_budget = self.config.settings().upload_budget;
        while upload_budget > 0 && budget.allow(StreamQueue::Upload) {
            let Some(result) = self.mesh_ready.pop_front() else { break };
            let current = self.mesh_version.get(&result.pos).copied().unwrap_or(0);
            if result.epoch != self.stream_epoch
                || result.seq != current
                || !self.streamer.is_active(result.pos)
            {
                continue; // ficou obsoleto esperando o upload
            }
            #[cfg(feature = "experimental-mesh-sections-app")]
            let ab_metrics = if result.pos == crate::mesh_ab_scene::POS
                && self.mesh_ab_probe.as_ref().is_some_and(|p|p.pending()) {
                if let Some(p)=&result.partial {
                    Some((p.sections.iter().flatten().map(mesh_ab::mesh_bytes).sum::<usize>(),
                        p.sections.iter().flatten().count(),
                        matches!(p.work,crate::mesh_publication_probe::Work::Delta{..})))
                }else{
                    Some((result.sections.iter().map(mesh_ab::mesh_bytes).sum::<usize>(),result.sections.len(),false))
                }
            }else{None};
            let t = Instant::now();
            #[cfg(feature = "experimental-mesh-sections-app")]
            let result = {
                let mut result=result;
                if let Some(partial)=result.partial.take() {
                    use crate::mesh_publication_probe::{Outcome,Work};
                    let was_delta=matches!(partial.work,Work::Delta{..});
                    let outcome=partial_upload(self,partial);
                    budget.spend(StreamQueue::Upload,t.elapsed().as_secs_f32()*1000.0);
                    upload_budget-=1;
                    if matches!(outcome,Outcome::Published) {
                        uploaded+=1;
                        if let (Some(probe),Some((bytes,sections,delta)))=(&mut self.mesh_ab_probe,ab_metrics) {
                            probe.upload(result.pos,result.seq,result.worker_elapsed.as_secs_f64()*1000.,
                                t.elapsed().as_secs_f64()*1000.,bytes,sections,delta);
                        }
                    }
                    else if outcome==Outcome::NeedFull || (was_delta && outcome==Outcome::UploadFailed) {
                        self.queue_mesh(result.pos); // base invalidada: uma tentativa Full
                    } else if outcome==Outcome::UploadFailed {
                        // Falha de Full persistente (ex. VRAM insuficiente): não
                        // girar retry a cada frame. Próxima edição/recriação
                        // pede Full; buffers anteriores ficam intocados.
                        crate::diag::error("malha parcial: Full rejeitado; aguarda edição/recriação");
                    }
                    continue;
                }
                result
            };
            if let Some(gfx) = &mut self.gfx {
                gfx.upload_chunk(result.pos, &result.sections, result.connectivity);
                #[cfg(feature = "experimental-mesh-sections-app")]
                if let (Some(probe),Some((bytes,sections,delta)))=(&mut self.mesh_ab_probe,ab_metrics) {
                    probe.upload(result.pos,result.seq,result.worker_elapsed.as_secs_f64()*1000.,
                        t.elapsed().as_secs_f64()*1000.,bytes,sections,delta);
                }
            }
            budget.spend(StreamQueue::Upload, t.elapsed().as_secs_f32() * 1000.0);
            upload_budget -= 1;
            uploaded += 1;
        }
        uploaded
    }

    fn submit_snapshots(&mut self, budget: &mut FrameBudget) -> usize {
        self.submit_snapshots_impl(budget,
            #[cfg(feature = "experimental-mesh-sections-app")]
            |app,pos|app.gfx.as_ref().and_then(|g|g.chunks.get(&pos)).and_then(|c|c.ticket),
        )
    }

    fn submit_snapshots_impl(&mut self,budget:&mut FrameBudget,
        #[cfg(feature = "experimental-mesh-sections-app")]
        mut gpu_ticket:impl FnMut(&Self,ChunkPos)->Option<crate::mesh_publication_probe::Ticket>,
    )->usize {
        let mut submitted = 0;
        let in_flight_cap = self.config.settings().mesh_in_flight;
        // Snapshot é copiado na thread principal (~1 ms cada): orçamento
        // de tempo total do frame manda, não só o teto em voo. E sai
        // primeiro o chunk mais perto/à frente, não o mais antigo da fila.
        let center = ChunkPos::from_world(
            self.player.pos.x.floor() as i32,
            self.player.pos.z.floor() as i32,
        );
        let focus = ChunkPos::from_world(
            (self.player.pos.x + (self.player.vel.x * 2.0).clamp(-64.0, 64.0)).floor() as i32,
            (self.player.pos.z + (self.player.vel.z * 2.0).clamp(-64.0, 64.0)).floor() as i32,
        );
        while self.meshing.in_flight() < in_flight_cap && budget.allow(StreamQueue::Snapshot) {
            #[cfg(feature = "experimental-mesh-sections-app")]
            if self.mesh_partial.is_some() && self.meshing.in_flight()+self.mesh_ready.len() >= in_flight_cap {
                break; // snapshots retidos: mesmo teto de resultados + trabalhos em voo
            }
            if self.mesh_queue.is_empty() {
                break;
            }
            let best = self
                .mesh_queue
                .iter()
                .enumerate()
                .min_by_key(|(_, p)| 2 * p.dist2(center) + p.dist2(focus))
                .map(|(i, _)| i)
                .unwrap_or(0);
            let Some(pos) = self.mesh_queue.remove(best) else { break };
            if !self.mesh_queued.remove(&pos) || !self.streamer.is_active(pos) {
                continue;
            }
            let Some(chunk) = self.world.chunk(pos) else { continue };
            // Tint de bioma só na dimensão principal (seed base).
            let tint_seed = if self.world.dimension == Dimension::Overworld {
                Some(self.base_seed)
            } else {
                None
            };
            let t = Instant::now();
            let snapshot = if self.snapshot_legacy {
                let mask = crate::meshing::resident_mask(pos, |p| self.world.chunk(p).is_some());
                let mut snapshot = ChunkSnapshot::capture_tinted_resident(
                    chunk,
                    |p| self.world.get_block(p),
                    |p| self.world.get_light(p),
                    tint_seed,
                    |p| crate::meshing::mask_is_resident(mask,pos,p),
                );
                snapshot.copy_lit_furnaces_from(&self.world);
                snapshot
            } else {
                ChunkSnapshot::capture_world(chunk, &self.world, tint_seed)
            };
            let measured = self.snapshot_probe.as_ref().map(|_|t.elapsed().as_secs_f32()*1000.0);
            let seq = self.mesh_version.get(&pos).copied().unwrap_or(0);
            #[cfg(feature = "experimental-mesh-sections-app")]
            let snapshot=if self.mesh_partial.is_some() {
                let ticket=gpu_ticket(self,pos);
                let state=self.mesh_partial.as_mut().unwrap();
                // Usa sequência real; nenhum contador paralelo e nenhum
                // pedido fora do teto do pool/scheduler de streaming.
                if !state.submit(&mut self.meshing,pos,snapshot,&self.world.registry,ticket) {
                    self.queue_mesh(pos);
                    break;
                }
                None
            } else { Some(snapshot) };
            #[cfg(feature = "experimental-mesh-sections-app")]
            if let Some(snapshot)=snapshot {
                self.meshing.submit(self.stream_epoch,seq,snapshot,self.world.registry.clone());
            }
            #[cfg(not(feature = "experimental-mesh-sections-app"))]
            self.meshing.submit(self.stream_epoch,seq,snapshot,self.world.registry.clone());
            budget.spend(StreamQueue::Snapshot, t.elapsed().as_secs_f32() * 1000.0);
            #[cfg(feature = "experimental-mesh-sections-app")]
            if let Some(probe)=&mut self.mesh_ab_probe {
                probe.capture(pos,seq,t.elapsed().as_secs_f64()*1000.);
            }
            if let (Some(probe),Some(ms)) = (&mut self.snapshot_probe,measured) {
                probe.record(ms,self.snapshot_legacy); // uma captura enviada ao pool
            }
            submitted += 1;
        }
        submitted
    }

    /// Alterna o preset gráfico (tecla P): raio, sombra, névoa e
    /// orçamentos mudam na hora, sem remesh.
    fn right_vec(&self) -> Vec3 {
        let (sy, cy) = self.player.yaw.sin_cos();
        Vec3::new(cy, 0.0, -sy)
    }

    /// Voz da espécie do mob (sons externos por espécie; antes
    /// era porco p/ todo passivo e zumbi p/ todo hostil).
    fn mob_voice(kind: MobKind) -> Sound {
        Sound::MobAmbient(match kind {
            MobKind::Pig => MobVoice::Pig,
            MobKind::Cow => MobVoice::Cow,
            MobKind::Chicken => MobVoice::Chicken,
            MobKind::Squid=>MobVoice::Squid,MobKind::GlowSquid=>MobVoice::GlowSquid,
            MobKind::Sheep => MobVoice::Sheep,
            MobKind::Rabbit => MobVoice::Rabbit,
            MobKind::Zombie => MobVoice::Zombie,
            MobKind::Spider => MobVoice::Spider,
            MobKind::Enderman => MobVoice::Enderman,
            MobKind::Villager => MobVoice::Villager,
            MobKind::Golem => MobVoice::IronGolem,
            MobKind::Blaze => MobVoice::Blaze,
            MobKind::Ghast => MobVoice::Ghast,
            MobKind::WitherSkeleton => MobVoice::WitherSkeleton,
            MobKind::Skeleton => MobVoice::Skeleton,
            MobKind::Creeper => MobVoice::Creeper,
            MobKind::PigZombie => MobVoice::ZombifiedPiglin,
        })
    }

    fn play_at_block(&mut self, sound: Sound, block: IVec3) {
        let pos = Vec3::new(block.x as f32 + 0.5, block.y as f32 + 0.5, block.z as f32 + 0.5);
        let (listener, right) = (self.player.eye(), self.right_vec());
        self.audio.play_at(sound, listener, right, pos);
    }

    fn cycle_preset(&mut self) {
        self.config.preset = self.config.preset.next();
        let settings = self.config.settings();
        self.config.radius = settings.radius;
        self.streamer.set_radius(settings.radius);
        if let Some(gfx) = &mut self.gfx {
            gfx.apply_graphics_settings(settings);
        }
        self.sync_settings_from_game();
        println!(
            "Preset gráfico: {} (raio {}, sombra {})",
            self.config.preset.name(),
            settings.radius,
            if settings.shadow_resolution == 0 {
                "desligada".to_string()
            } else {
                settings.shadow_resolution.to_string()
            }
        );
    }

    /// Teclas modificadoras apertadas, traduzidas para o mapeamento
    /// puro de `crate::keys` (Shift = correr/shift-clique de tela;
    /// Control = agachar/modificador de mundo).
    fn mod_keys(&self) -> Vec<ModKey> {
        self.keys
            .iter()
            .filter_map(|code| match code {
                KeyCode::ShiftLeft => Some(ModKey::ShiftLeft),
                KeyCode::ShiftRight => Some(ModKey::ShiftRight),
                KeyCode::ControlLeft => Some(ModKey::ControlLeft),
                KeyCode::ControlRight => Some(ModKey::ControlRight),
                _ => None,
            })
            .collect()
    }

    fn set_grab(&mut self, grab: bool) {
        if !grab {
            self.hotbar_scroll_remainder = 0.0;
            self.bow_draw.cancel();
            self.eating.cancel();
            self.shield.cancel();
            self.mouse_right = false;
        }
        if let Some(gfx) = &self.gfx {
            if grab {
                let _ = gfx
                    .window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| gfx.window.set_cursor_grab(CursorGrabMode::Confined));
                gfx.window.set_cursor_visible(false);
            } else {
                let _ = gfx.window.set_cursor_grab(CursorGrabMode::None);
                gfx.window.set_cursor_visible(true);
            }
        }
        self.grabbed = grab;
    }

    fn select_hotbar(&mut self, index: usize) {
        if index != self.survival.inventory.selected {
            self.bow_draw.cancel();
            self.eating.cancel();
            if self.shield.hand() != Some(crate::shield::ShieldHand::Off) {
                self.shield.cancel();
            }
        }
        self.survival.inventory.set_selected(index);
    }

    fn scroll_wheel(&mut self, delta: MouseScrollDelta) {
        if self.advancement_screen.is_some(){return;}
        let vertical = match delta {
            MouseScrollDelta::LineDelta(_, y) => -f64::from(y),
            MouseScrollDelta::PixelDelta(p) => -p.y / 40.0,
        };
        if !vertical.is_finite() || vertical == 0.0 {
            return;
        }
        let lines = vertical.round() as i32;
        if self.screen != ShellScreen::Playing {
            self.hotbar_scroll_remainder = 0.0;
            if lines != 0 {
                self.shell_wheel(lines);
            }
        } else if self.creative_inventory_open() && !self.creative_personal {
            self.hotbar_scroll_remainder = 0.0;
            if lines != 0 {
                let total = self.creative_filtered().len();
                let page = self.creative_page as i32 + lines.signum();
                self.creative_page = creative_clamp_page(page.max(0) as usize, total);
            }
        } else if let Some(pos) = self.terminal_open {
            self.hotbar_scroll_remainder = 0.0;
            if lines != 0 {
                let total = self.terminal_total(pos);
                self.terminal_scroll.scroll_by(lines.saturating_mul(3), total);
            }
        } else if self.ui_open || !self.grabbed || self.survival.is_dead() {
            self.hotbar_scroll_remainder = 0.0;
        } else {
            // High-resolution wheels can report fractions of a step.
            if self.hotbar_scroll_remainder.signum() != vertical.signum() {
                self.hotbar_scroll_remainder = 0.0;
            }
            let pending = self.hotbar_scroll_remainder + vertical;
            let steps = pending.trunc();
            self.hotbar_scroll_remainder = pending.fract();
            if steps != 0.0 {
                let slots = crate::item::HOTBAR_SLOTS as i32;
                let offset = (steps % f64::from(slots)) as i32;
                let target = (self.survival.inventory.selected as i32 + offset).rem_euclid(slots);
                self.select_hotbar(target as usize);
            }
        }
    }

    fn swap_secondary(&mut self) {
        if self.survival.swap_offhand(&self.items) {
            self.bow_draw.cancel();
            self.eating.cancel();
            self.shield.cancel();
            self.drink = None;
            self.viewmodel.trigger_equip();
            self.audio.play(Sound::UiClick, 0.35);
        }
    }

    fn held_stack(&self) -> Option<ItemStack> {
        self.survival.inventory.held()
    }

    /// Quebra contínua segurando o botão esquerdo. No criativo é instantânea
    /// (com um respiro entre blocos); no survival respeita dureza/ferramenta,
    /// dropa o item no mundo e gasta durabilidade.
    /// Loot de um mob morto (drop + orbes de XP) na posição dele.
    fn mob_loot(
        &mut self,
        kind: MobKind,
        pos: Vec3,
        mut mob: Option<Mob>,
        killed_by_player: bool,
    ) {
        // Projeção do ecossistema que morreu: o registro regional
        // perde o indivíduo no ledger (jogador ou ambiente).
        if let Some(eco_id) = mob.as_ref().and_then(|m| m.eco_id) {
            if let Some(eco) = &self.eco {
                eco.remover_animal(
                    eco_id,
                    if killed_by_player {
                        EcoCause::Player
                    } else {
                        EcoCause::Ambiente
                    },
                );
            }
            self.eco_projecao.esquecer(eco_id);
        }
        let data = crate::vanilla_data::global();
        let (stacks, xp) = match mob.as_mut() {
            Some(m) => m.death_loot_with(data, &self.items, killed_by_player),
            None => {
                // Morte sem o mob na mão (queimado no sol): sorteia
                // igual, pegando fogo para o `furnace_smelt`.
                let mut ghost = Mob::new(kind, pos, (pos.x as i64 as u64) ^ 0xD1E5);
                ghost.burn_timer = 0.5;
                ghost.death_loot_with(data, &self.items, killed_by_player)
            }
        };
        for stack in stacks {
            self.drops.push(DroppedItem::new(stack, pos + Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.0, 2.0, 0.0)));
        }
        self.orbs.extend(split_xp_orbs(xp, pos + Vec3::new(0.0, 0.5, 0.0)));
    }

    /// Distância do raio do olhar até o chefe, se ele estiver na mira
    /// e na dimensão final.
    fn dragon_ray_hit(&self) -> Option<f32> {
        if self.world.dimension != Dimension::Final {
            return None;
        }
        let boss = self.endgame.boss.as_ref()?;
        ray_hit_aabb(boss.aabb(), self.player.eye(), self.player.look_dir(), 6.0)
    }

    fn on_end_crystal_destroyed(&mut self, pos: IVec3) {
        self.explode_crystal_from(pos,self.survival.mode.is_creative());
    }
    fn explode_crystal_from(&mut self,pos:IVec3,creative_attacker:bool){
        let was_linked = crystal_index_at(pos).is_some_and(|index| {
            let linked = self.endgame.crystal_link.linked() == Some(index);
            self.endgame.break_crystal(index) && linked
        });
        let center = Vec3::new(
            pos.x as f32 + 0.5,
            pos.y as f32 + 0.5,
            pos.z as f32 + 0.5,
        );
        self.blast_item_frames(center,8.0,creative_attacker);
        let player_dist = (self.player.pos + Vec3::new(0.0, 0.9, 0.0) - center).length();
        let player_damage = crystal_explosion_damage(player_dist);
        if player_damage > 0.0 {
            let (applied, _) =
                self.survival.damage_reduced(player_damage, &self.items);
            if applied > 0.0 {
                println!("Cristal explodiu: -{applied:.0} de vida");
            }
        }
        let dragon_hit = match self.endgame.boss.as_mut() {
            Some(boss) if was_linked => Some((boss.hurt(10.0), boss.pos)),
            _ => None,
        };
        if let Some((true, pos)) = dragon_hit {
            self.on_dragon_death(pos);
        }
        println!(
            "Cristal quebrado. Restam {} cristais.",
            self.endgame.crystals_alive()
        );
    }

    /// Morte do chefe: chuva de XP, portal de saída + ovo no centro da
    /// ilha e estado persistido (não renasce nesta fase).
    fn on_dragon_death(&mut self, death_pos: Vec3) {
        self.audio.play(Sound::Boss, 1.0);
        self.audio.play(Sound::Explosion, 0.7);
        self.endgame.boss = None;
        self.endgame.boss_defeated = true;
        self.endgame.dragon_breath.stop_perched();
        // Chuva de XP em orbes ao redor do centro da ilha/saída.
        self.orbs.extend(crate::endgame::dragon_victory_orbs());
        let _ = death_pos;
        if !self.endgame.exit_portal_built {
            self.endgame.exit_portal_built = true;
            for cell in build_exit_portal(&mut self.world) {
                self.queue_affected(cell);
            }
        }
        self.ensure_inner_gateway();
        println!("O dragao do vazio caiu! Chuva de XP, ovo no centro da ilha e portal de saida aberto.");
    }


    fn ensure_inner_gateway(&mut self) {
        if self.world.dimension != Dimension::Final || !self.endgame.boss_defeated {
            return;
        }
        let at = crate::endgame::EndGatewayPair::for_seed(self.world.seed).inner;
        if let Some(changed) = crate::endgame::build_gateway(&mut self.world, at) {
            self.queue_affected_many(&changed);
        }
    }

    fn try_end_gateway(&mut self, at: IVec3) {
        use crate::endgame::{build_gateway, gateway_landing, EndGatewayPair};
        if self.world.dimension != Dimension::Final || !self.endgame.boss_defeated
            || self.endgame.gateway_cooldown > 0.0
            || self.world.get_block(at) != crate::block::END_GATEWAY
        {
            return;
        }
        let Some((exit, landing)) = EndGatewayPair::for_seed(self.world.seed).route(at) else {
            return;
        };
        let Some(arrival) = gateway_landing(&mut self.world, landing) else {
            return; // Sem piso/cabeça livre: não teleporta para morte/sufocamento.
        };
        let Some(changed) = build_gateway(&mut self.world, exit) else {
            return;
        };
        self.queue_affected_many(&changed);
        self.detach_vehicle();
        self.swim_audio.reset();
        self.player.pos = arrival;
        self.player.vel = Vec3::ZERO;
        self.player.knockback = Vec3::ZERO;
        self.player.gliding = false;
        self.player.rocket_timer = 0.0;
        self.fall_peak_y = arrival.y;
        self.endgame.gateway_cooldown = 2.0;
        // Mesma dimensão: mantém os trabalhos e malhas existentes.
        // O piso de chegada já foi garantido pela validação de destino.
        let cell = arrival.block_pos();
        let center = ChunkPos::from_world(cell.x, cell.z);
        for pos in self.streamer.prime(&mut self.world, center, 0) {
            self.falling.loaded(&self.world, pos);
            self.horses.spawn_chunk(&self.world, pos);
            self.campfire_view.load(&self.world, pos);
            self.cod.spawn_chunk(&self.world, pos);
            self.queue_chunk_and_neighbors(pos);
        }
        self.audio.play(Sound::Portal, 0.8);
    }

    fn wither_ray_hit(&self) -> Option<f32> {
        let boss = self.wither.as_ref()?;
        ray_hit_aabb(boss.aabb(), self.player.eye(), self.player.look_dir(), 6.0)
    }

    fn on_wither_death(&mut self, death_pos: Vec3) {
        self.audio.play(Sound::Boss, 1.0);
        self.audio.play(Sound::Explosion, 0.7);
        self.wither = None;
        let star = ItemStack::new(&self.items, ITEM_NETHER_STAR, 1);
        self.drops.push(DroppedItem::new(star, death_pos, Vec3::new(0.0, 2.0, 0.0)));
        self.orbs.extend(split_xp_orbs(WITHER_XP, death_pos));
        println!("O chefe wither caiu! Ele dropou a estrela do vazio (farol: vidro + estrela + obsidiana).");
    }

    /// Explosão contida do chefe (inicial ou crânio): quebra bloco só
    /// com raio > 0 (fora do pacífico), machuca jogador/mobs por
    /// distância e aplica murcha. `hurt_player` falso quando o crânio
    /// já aplicou o dano direto no jogador.
    /// Efeito comum das explosões de blocos do jogo. A fonte decide
    /// separadamente sobre dano/efeitos no jogador e nos mobs.
    fn ground_blast(&mut self, center: Vec3, radius: i32, covered:bool) {
        if radius <= 0 { return; }
        self.blast_item_frames_with_cover(center,(radius*2) as f32,false,covered);
        let (changed, destroyed) = crate::structures::explode_destroyed(
            &mut self.world, center.block_pos(), radius,
        );
        self.frame_blast_chain(&destroyed,radius,false);
        self.explosion_drops(&destroyed, radius);
        self.queue_affected_many(&changed);
        for pos in changed {
            self.redstone.notify(pos);
            self.fluids.notify(pos);
            if self.world.get_block(pos).is_air() { self.beacons.remove(&pos); }
        }
    }

    fn creeper_blast(&mut self, center: Vec3) {
        let radius = crate::mobs::CREEPER_BLAST_RADIUS;
        let exposure = crate::mobs::creeper_blast_exposure(&self.world, center, self.player.pos);
        let distance = (self.player.pos + Vec3::new(0.0, 0.9, 0.0) - center).length();
        let impact = exposure * (1.0 - distance / crate::mobs::CREEPER_DAMAGE_REACH).clamp(0.0, 1.0);
        let (listener, right) = (self.player.eye(), self.right_vec());
        self.audio.play_at(Sound::Explosion, listener, right, center);
        if impact > 0.0 && self.survival.mode == GameMode::Survival && !self.survival.is_dead() {
            let damage = self.hostile_damage(18.0 * impact);
            let (applied, _) = self.survival.damage_reduced(damage, &self.items);
            if applied > 0.0 {
                let away = self.player.pos - center;
                let dir = Vec3::new(away.x,0.0,away.z).normalized();
                self.player.knockback = self.player.knockback
                    + (dir * 5.0 + Vec3::new(0.0,2.0,0.0)) * impact;
                self.audio.play(Sound::Hurt, 0.65);
            }
        }
        self.ground_blast(center, radius,true);
    }

    fn wither_explosion(&mut self, center: Vec3, radius: i32, hurt_player: bool) {
        if radius <= 0 {
            return;
        }
        self.audio.play(Sound::Explosion, 0.8);
        self.ground_blast(center, radius,false);
        let reach = radius as f32 + 4.0;
        if hurt_player && self.survival.mode == GameMode::Survival && !self.survival.is_dead() {
            let player_center = self.player.pos + Vec3::new(0.0, 0.9, 0.0);
            let dist = (player_center - center).length();
            if dist < reach {
                let damage = self.hostile_damage(12.0 * (1.0 - dist / reach));
                let (applied, _) = self.survival.damage_reduced(damage, &self.items);
                let dir = Vec3::new(player_center.x - center.x, 0.0, player_center.z - center.z).normalized();
                self.player.knockback = self.player.knockback + dir * 7.0 + Vec3::new(0.0, 3.0, 0.0);
                self.survival.effects.apply_java_duration(EffectKind::Wither, 0, WITHER_EFFECT_SECS);
                println!("Explosao do wither: -{applied:.0} de vida e murcha ({:.0}/20)", self.survival.health);
            }
        }
        for index in (0..self.mobs.len()).rev() {
            let mob_center = self.mobs[index].pos + Vec3::new(0.0, self.mobs[index].def().height * 0.5, 0.0);
            let dist = (mob_center - center).length();
            if dist >= reach {
                continue;
            }
            let damage = 12.0 * (1.0 - dist / reach);
            self.mobs[index].effects.apply_java_duration(EffectKind::Wither, 0, WITHER_EFFECT_SECS);
            let dir = Vec3::new(mob_center.x - center.x, 0.0, mob_center.z - center.z);
            if self.mobs[index].hurt(damage, dir) {
                let mob = self.mobs.remove(index);
                let (kind, pos) = (mob.kind, mob.pos);
                self.mob_loot(kind, pos, Some(mob), false);
            }
        }
    }

    /// Colocou um crânio: se completou o T de areia de almas, invoca
    /// o chefe (um por dimensão; com chefe vivo o T fica intacto).
    fn try_summon_wither(&mut self, placed: IVec3) {
        let Some((spawn, cells)) = detect_summon(&self.world, placed) else { return };
        if self.wither.is_some() {
            println!("Ja existe um chefe wither vivo nesta dimensao; o T ficou intacto.");
            return;
        }
        for cell in cells {
            self.world.set_block(cell, crate::block::AIR);
            self.queue_affected(cell);
            self.redstone.notify(cell);
            self.fluids.notify(cell);
        }
        self.wither = Some(WitherBoss::new(spawn));
        self.audio.play(Sound::Boss, 1.0);
        println!("O chefe wither despertou! Afaste-se: ele carrega invencivel e explode ao terminar.");
    }

    /// Botão direito no farol: sem pagamento mostra estado/instrução;
    /// com item de pagamento na mão, consome 1 e gira para a próxima
    /// escolha liberada pela pirâmide (no nível 4 inclui as opções
    /// com regeneração secundária). Control força colocar bloco.
    fn use_beacon(&mut self, pos: IVec3) {
        let level = beacon_level(&self.world, pos);
        let state = *self.beacons.entry(pos).or_default();
        if level == 0 {
            println!("Farol apagado: precisa de piramide de blocos minerais embaixo (3x3, 5x5, 7x7, 9x9 de ferro/ouro/diamante/esmeralda) e ceu livre acima.");
            return;
        }
        let held = self.held_stack().map(|st| st.item);
        if !held.map(is_beacon_payment).unwrap_or(false) {
            let current = state.effect.map(|e| e.name()).unwrap_or("nenhum");
            println!(
                "Farol nivel {level} (alcance {:.0}): efeito atual {current}{}. Segure barra de ferro/ouro, diamante ou esmeralda e clique para pagar e girar a escolha.",
                beacon_range(level),
                if state.secondary_regen { " + regeneracao" } else { "" }
            );
            return;
        }
        let mut choices: Vec<(EffectKind, bool)> = BEACON_EFFECTS
            .into_iter()
            .filter(|effect| beacon_effect_min_level(*effect) <= level)
            .map(|effect| (effect, false))
            .collect();
        if level >= 4 {
            for effect in BEACON_EFFECTS {
                if effect != EffectKind::Regeneration {
                    choices.push((effect, true));
                }
            }
        }
        let current = state.effect.map(|effect| (effect, state.secondary_regen));
        let next = match current.and_then(|c| choices.iter().position(|choice| *choice == c)) {
            Some(index) => choices[(index + 1) % choices.len()],
            None => choices[0],
        };
        if self.survival.mode == GameMode::Survival {
            let slot = self.survival.inventory.selected;
            self.survival.inventory.consume_from(slot, 1);
        }
        self.beacons.insert(pos, BeaconState { effect: Some(next.0), secondary_regen: next.1 });
        self.audio.play(Sound::UiClick, 0.8);
        println!(
            "Farol nivel {level}: efeito {} {}{} no alcance {:.0}. Clique de novo com pagamento para girar.",
            next.0.name(),
            if level >= 4 && !next.1 { "II" } else { "I" },
            if next.1 { " + regeneracao I" } else { "" },
            beacon_range(level)
        );
        self.beacon_timer = 0.0;
    }

    /// Pulso dos faróis (1x/s): reaplica o efeito escolhido em quem
    /// está no alcance da pirâmide completa.
    fn beacon_tick(&mut self, dt: f32) {
        self.beacon_timer -= dt;
        if self.beacon_timer > 0.0 {
            return;
        }
        self.beacon_timer = 1.0;
        if self.beacons.is_empty() || self.survival.is_dead() {
            return;
        }
        let positions: Vec<IVec3> = self.beacons.keys().copied().collect();
        for pos in positions {
            if self.world.get_block(pos) != crate::block::BEACON {
                self.beacons.remove(&pos);
                continue;
            }
            let Some(state) = self.beacons.get(&pos).copied() else { continue };
            let Some(effect) = state.effect else { continue };
            let level = beacon_level(&self.world, pos);
            if level < beacon_effect_min_level(effect) {
                continue;
            }
            if beacon_covers(level, pos, self.player.pos) {
                let amplifier = beacon_amplifier(level, state.secondary_regen);
                self.survival.effects.apply_java_duration(effect, amplifier, beacon_duration(level));
                if state.secondary_regen && level >= 4 {
                    self.survival.effects.apply_java_duration(EffectKind::Regeneration, 0, beacon_duration(level));
                }
            }
        }
    }

    fn elytra_equipped_usable(&self) -> bool {
        self.survival.armor[1]
            .filter(|stack| stack.item == ITEM_ELYTRA)
            .map(|stack| elytra_usable(stack.durability))
            .unwrap_or(false)
    }

    /// Golpe corpo a corpo: se há mob na mira mais perto que o bloco,
    /// bate nele em vez de quebrar. Devolve true se acertou.
    fn attack_tick(&mut self) -> bool {
        if self.attack_cooldown > 0.0 {
            return false;
        }
        let eye = self.player.eye();
        let dir = self.player.look_dir();
        // Chefe wither na mira (qualquer dimensão).
        if let Some(wither_dist) = self.wither_ray_hit().filter(|d| *d <= 4.5) {
            let block_closer = raycast(&self.world, eye, dir, 6.0)
                .map(|hit| hit.distance < wither_dist)
                .unwrap_or(false);
            let mob_closer = nearest_mob_hit(&self.mobs, eye, dir, 3.8)
                .map(|(_, dist)| dist < wither_dist)
                .unwrap_or(false);
            if !block_closer && !mob_closer {
                self.attack_cooldown = 0.4;
                self.breaking.reset();
                let damage = if self.survival.mode.is_creative() {
                    100.0
                } else {
                    (attack_damage(self.held_stack(), &self.items)
                        + self.survival.effects.attack_bonus())
                    .max(0.0)
                };
                let (died, pos) = match self.wither.as_mut() {
                    Some(boss) => (boss.hurt(damage, false), boss.pos),
                    None => (false, Vec3::ZERO),
                };
                if self.survival.mode == GameMode::Survival {
                    crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
                    self.survival.add_exhaustion(0.1);
                }
                if died {
                    self.on_wither_death(pos);
                }
                return true;
            }
        }
        // Chefe na mira (alcance corpo a corpo até a caixa dele).
        if let Some(dragon_dist) = self.dragon_ray_hit().filter(|d| *d <= 4.5) {
            let block_closer = raycast(&self.world, eye, dir, 6.0)
                .map(|hit| hit.distance < dragon_dist)
                .unwrap_or(false);
            let mob_closer = nearest_mob_hit(&self.mobs, eye, dir, 3.8)
                .map(|(_, dist)| dist < dragon_dist)
                .unwrap_or(false);
            if !block_closer && !mob_closer {
                self.attack_cooldown = 0.4;
                self.breaking.reset();
                let damage = if self.survival.mode.is_creative() {
                    100.0
                } else {
                    (attack_damage(self.held_stack(), &self.items)
                        + self.survival.effects.attack_bonus())
                    .max(0.0)
                };
                let (died, pos) = match self.endgame.boss.as_mut() {
                    Some(boss) => (boss.hurt(damage), boss.pos),
                    None => (false, Vec3::ZERO),
                };
                if self.survival.mode == GameMode::Survival {
                    crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
                    self.survival.add_exhaustion(0.1);
                }
                if died {
                    self.on_dragon_death(pos);
                }
                return true;
            }
        }
        let Some((index, dist)) = nearest_mob_hit(&self.mobs, eye, dir, 3.8) else {
            return false;
        };
        if let Some(hit) = raycast(&self.world, eye, dir, 6.0) {
            if hit.distance < dist {
                return false; // bloco na frente do mob
            }
        }
        self.attack_cooldown = 0.4;
        self.breaking.reset();
        let damage = if self.survival.mode.is_creative() {
            100.0
        } else {
            (attack_damage(self.held_stack(), &self.items) + self.survival.effects.attack_bonus())
                .max(0.0)
        };
        let hit_pos = self.mobs[index].pos + Vec3::new(0.0, 0.9, 0.0);
        self.particles
            .burst_hit(hit_pos, crate::texture::TILE_WOOL);
        let mob = &mut self.mobs[index];
        let died = mob.hurt(damage, dir);
        let (kind, pos) = (mob.kind, mob.pos);
        let (listener, right) = (self.player.eye(), self.right_vec());
        self.audio.play_at(Self::mob_voice(kind), listener, right, pos);
        if self.survival.mode == GameMode::Survival {
            crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
            self.survival.add_exhaustion(0.1);
        }
        if died {
            let mob = self.mobs.remove(index);
            self.mob_loot(kind, pos, Some(mob), true);
        }
        true
    }

    fn refresh_piston_edits(&mut self) {
        let edits = self.redstone.piston_edits().to_vec();
        for pos in self.redstone.take_piston_eggs() {
            let item = ItemStack::new(&self.items, crate::item::ITEM_DRAGON_EGG, 1);
            self.drops.push(DroppedItem::from_block(item,pos));
        }
        for pos in edits {
            self.fluids.notify(pos);
            self.check_chorus_neighbors(pos);
            self.pop_unsupported(pos);
        }
    }

    fn prune_ladder_support(&mut self, edited: IVec3) {
        let removed = crate::building::prune_ladders_at_support(&mut self.world, edited);
        for pos in removed {
            self.queue_affected(pos);
            self.fluids.notify(pos);
            if self.survival.mode == GameMode::Survival {
                let ladder = ItemStack::new(&self.items,crate::item::ITEM_LADDER,1);
                self.drops.push(DroppedItem::from_block(ladder,pos));
            }
        }
    }

    /// Planta/tocha que perdeu o apoio cai como item.
    fn notify_falling(&mut self,pos:IVec3) {
        self.falling.notice(&self.world,pos,self.streamer.is_active(ChunkPos::from_world(pos.x,pos.z)));
    }

    fn tick_falling(&mut self,dt:f32) {
        let streamer=&self.streamer;
        let mut outcome=self.falling.advance(&mut self.world,dt,|cp|streamer.is_active(cp));
        if !outcome.changed.is_empty() {
            outcome.changed.sort_unstable_by_key(|p|(p.x,p.z,p.y));
            outcome.changed.dedup();
            self.fluids.notify_external_voxel_light(&mut self.world,&outcome.changed);
            self.queue_affected_many(&outcome.changed);
            for &pos in &outcome.changed {
                self.fluids.notify(pos);
                self.redstone.notify(pos);
                self.pop_unsupported(pos);
            }
        }
        for record in outcome.drops {
            let item = match record.block {
                crate::block::SAND => crate::item::ITEM_SAND,
                crate::block::GRAVEL => crate::item::ITEM_GRAVEL,
                crate::block::DRAGON_EGG => crate::item::ITEM_DRAGON_EGG,
                _ => continue,
            };
            let stack=ItemStack::new(&self.items,item,1);
            self.drops.push(DroppedItem::from_block(stack,record.pos));
        }
    }

    fn check_chorus_support_on_arrival(&mut self, at:ChunkPos) {
        for flower in self.world.take_chorus_support(at) {
            self.check_chorus_flower(flower,true);
        }
    }

    fn check_chorus_flower(&mut self, pos:IVec3, missing_candidate:bool) {
        if !(1..crate::chunk::WORLD_HEIGHT).contains(&pos.y) { return; }
        if !self.world.is_resident(pos) {
            if missing_candidate {
                self.world.defer_chorus_support(ChunkPos::from_world(pos.x,pos.z),pos);
            }
            return;
        }
        if self.world.get_block(pos)!=crate::block::CHORUS_FLOWER { return; }
        use crate::farming::ChorusSupport::*;
        match crate::farming::chorus_flower_support(&self.world,pos) {
            Supported=>{},
            Deferred(neighbor)=>self.world.defer_chorus_support(neighbor,pos),
            Unsupported=>{
                self.world.set_block(pos,crate::block::AIR);
                self.queue_affected(pos);
                self.redstone.notify(pos);
                self.fluids.notify(pos);
                // Perder o apoio não é colher uma flor pelo jogador.
            }
        }
    }

    fn check_chorus_neighbors(&mut self, at:IVec3) {
        self.check_chorus_flower(at+IVec3::new(0,1,0),false);
        for offset in crate::farming::CHORUS_NEIGHBORS {
            self.check_chorus_flower(at+offset,false);
        }
    }

    fn pop_unsupported(&mut self, below: IVec3) {
        let lost=self.world.update_frames_at_edit(below);
        for f in lost { self.frame_break_drops(f,false); }
        self.prune_sign_support(Some(below));
        self.notify_falling(below);
        self.prune_ladder_support(below);
        for delta in [IVec3::new(0,1,0),IVec3::new(0,0,-1),IVec3::new(0,0,1),
            IVec3::new(1,0,0),IVec3::new(-1,0,0)] {
            let at=below+delta;
            if crate::block::dragon_head_support(at,self.world.get_block(at))==Some(below)
                && !self.world.is_solid(below)
            {
                self.world.set_block(at,crate::block::AIR);
                self.queue_affected(at);
                self.redstone.notify(at);
                self.fluids.notify(at);
                if self.survival.mode==GameMode::Survival {
                    let stack=ItemStack::new(&self.items,crate::item::ITEM_DRAGON_HEAD,1);
                    self.drops.push(DroppedItem::from_block(stack,at));
                }
            }
        }
        if let Some(door) = crate::building::prune_door_at_support(&mut self.world, below) {
            for removed in std::iter::once(door.lower).chain(door.upper) {
                self.queue_affected(removed);
                self.redstone.notify(removed);
                self.fluids.notify(removed);
            }
            if self.survival.mode == GameMode::Survival {
                let stack = ItemStack::new(&self.items, crate::item::ITEM_WOODEN_DOOR, 1);
                self.drops.push(DroppedItem::from_block(stack, door.lower));
            }
        }
        // Lanterna pendurada no bloco que quebrou: cai junto.
        let hanging = IVec3::new(below.x, below.y - 1, below.z);
        if self.world.get_block(hanging) == crate::block::LANTERN_HANGING
            && !lantern_supported(&self.world, hanging)
        {
            self.world.set_block(hanging, crate::block::AIR);
            self.queue_affected(hanging);
            if self.survival.mode == GameMode::Survival {
                let def = *self.world.registry.get(crate::block::LANTERN_HANGING);
                for stack in block_drops(
                    crate::block::LANTERN_HANGING,
                    &def,
                    hanging,
                    None,
                    &self.items,
                    None,
                    false,
                ) {
                    self.drops.push(DroppedItem::from_block(stack, hanging));
                }
            }
        }
        let above = IVec3::new(below.x, below.y + 1, below.z);
        let id = self.world.get_block(above);
        let mushroom = crate::block::is_small_mushroom(id);
        if !mushroom && !needs_support(id) && !needs_floor_support(id)
            && crate::block::cake_bites(id).is_none()
        {
            return;
        }
        let support = self.world.get_block(below);
        let supported = if mushroom {
            crate::farming::mushroom_has_support(&self.world, above)
        } else if let Some((base, _)) = crate::block::crop_stage(id) {
            if base == crate::block::NETHER_WART_0 {
                support == crate::block::SOUL_SAND
            } else {
                support == FARMLAND
            }
        } else if wheat_stage(id).is_some() {
            support == FARMLAND
        } else if id == SAPLING {
            support == GRASS || support == DIRT || support == FARMLAND
        } else if id == SUGAR_CANE {
            cane_supported(&self.world, above)
        } else if crate::block::repeater_state(id).is_some() || crate::block::comparator_state(id).is_some() {
            crate::building::repeater_floor_supported(&self.world, below)
        } else {
            self.world.is_solid(below)
        };
        if supported {
            return;
        }
        self.world.set_block(above, crate::block::AIR);
        if crate::block::detector_rail_state(id).is_some() {
            self.carts.refresh_detector_cell(&self.world, above);
        }
        self.queue_affected(above);
        if crate::block::is_stone_plate(id) { self.redstone.notify_stone_plate(above); }
        else { self.redstone.notify(above); }
        if self.survival.mode == GameMode::Survival {
            let def = *self.world.registry.get(id);
            for stack in block_drops(id, &def, above, None, &self.items, None, false) {
                self.drops.push(DroppedItem::from_block(stack, above));
            }
        }
        // Cana empilhada: a de cima perdeu o apoio junto.
        self.pop_unsupported(above);
    }

    fn notify_frame(&mut self,f:crate::item_frame::ItemFrame){
        self.redstone.notify(f.support());
        self.redstone.notify(f.at);
    }

    fn drop_frame_stack(&mut self,f:crate::item_frame::ItemFrame,stack:ItemStack){
        self.drops.push(DroppedItem::new(stack,f.center()+f.normal()*0.20,
            f.normal()*0.7+Vec3::new(0.,0.4,0.)));
    }
    fn frame_break_drops(&mut self,f:crate::item_frame::ItemFrame,creative_attacker:bool){
        if !creative_attacker {
            if let Some(content)=f.stack(&self.items){self.drop_frame_stack(f,content);}
            let frame=ItemStack::new(&self.items,f.item_id(),1);
            self.drop_frame_stack(f,frame);
        }
        self.notify_frame(f);
    }
    fn strike_item_frame(&mut self,f:crate::item_frame::ItemFrame,creative_attacker:bool)->bool{
        let Some(previous)=self.world.attack_item_frame(f)else{return false;};
        if let Some(content)=previous.stack(&self.items){
            if !creative_attacker{self.drop_frame_stack(previous,content);}
            self.notify_frame(previous);
        }else{self.frame_break_drops(previous,creative_attacker);}
        true
    }
    fn blast_item_frames(&mut self,center:Vec3,reach:f32,creative_attacker:bool){
        self.blast_item_frames_with_cover(center,reach,creative_attacker,false);
    }
    fn blast_item_frames_with_cover(&mut self,center:Vec3,reach:f32,creative_attacker:bool,covered:bool){
        for f in self.world.explode_item_frames(center,reach,covered){
            self.frame_break_drops(f,creative_attacker);
        }
    }
    fn frame_blast_chain(&mut self,destroyed:&[(IVec3,crate::block::BlockId)],radius:i32,creative_attacker:bool){
        for &(pos,id) in destroyed {
            if id==crate::block::TNT {
                let p=Vec3::new(pos.x as f32+0.5,pos.y as f32+0.5,pos.z as f32+0.5);
                self.blast_item_frames(p,(radius*2) as f32,creative_attacker);
            }
        }
    }

    fn frame_hit(&self,eye:Vec3,dir:Vec3,reach:f32)->Option<crate::item_frame::ItemFrame>{
        let (f,d)=self.world.item_frames().iter().copied()
            .filter_map(|f|f.hit(eye,dir,reach).map(|d|(f,d)))
            .filter(|(f,_)|f.is_supported(&self.world))
            .min_by(|a,b|a.1.total_cmp(&b.1))?;
        if crate::raycast::raycast_selection(&self.world,eye,dir,reach).is_some_and(|h|h.distance<d)
            || nearest_mob_hit(&self.mobs,eye,dir,reach).is_some_and(|(_,distance)|distance<d)
            || self.dragon_ray_hit().is_some_and(|distance|distance<d)
            || self.wither_ray_hit().is_some_and(|distance|distance<d){return None;}
        Some(f)
    }
    fn attack_ship_frame(&mut self, eye: Vec3, dir: Vec3) -> bool {
        let reach=if self.survival.mode.is_creative(){5.0}else{3.0};
        let Some(f)=self.frame_hit(eye,dir,reach) else{return false;};
        self.breaking.reset();
        if !(self.mouse_left&&self.frame_attack_locked) {
            if self.strike_item_frame(f,self.survival.mode.is_creative()){
                self.attack_cooldown=0.4;
                self.frame_attack_locked=self.mouse_left;
            }
        }
        true
    }
    fn use_item_frame(&mut self,eye:Vec3,dir:Vec3,initial_click:bool)->bool{
        let reach=if self.survival.mode.is_creative(){5.0}else{3.0};
        let Some(f)=self.frame_hit(eye,dir,reach) else{return false;};
        if initial_click {
            let changed=if f.occupied(){self.world.rotate_frame_item(f)}
                else if let Some(stack)=self.held_stack(){
                    if self.world.insert_frame_item(f,stack,&self.items){
                        if self.survival.mode==GameMode::Survival{
                            self.survival.inventory.consume_from(self.survival.inventory.selected,1);
                        }
                        true
                    }else{false}
                }else{false};
            if changed{self.notify_frame(f);}
        }
        true
    }

    fn prune_sign_support(&mut self,edited:Option<IVec3>){
        for p in self.world.unsupported_signs(edited){
            self.world.set_block(p,crate::block::AIR);
            self.queue_affected(p);self.redstone.notify(p);self.fluids.notify(p);
            self.drops.push(DroppedItem::from_block(ItemStack::new(&self.items,crate::item::ITEM_OAK_SIGN,1),p));
        }
    }
    fn prune_item_frame_support(&mut self){
        for f in self.world.prune_item_frames(None){self.frame_break_drops(f,false);}
    }

    fn update_shulker_sentries(&mut self,targetable:bool,dt:f32) {
        if self.world.dimension!=Dimension::Final { return; }
        let target=(targetable && self.settings.difficulty!=crate::shell::Difficulty::Peaceful)
            .then(||self.player.aabb());
        let hits=self.endgame.shulkers.advance(&self.world,target,dt);
        for _ in 0..hits {
            let raw=self.hostile_damage(crate::shulker::HIT_DAMAGE);
            let (applied,_)=self.survival.damage_reduced(raw,&self.items);
            if applied>0. {
                self.survival.effects.apply(EffectKind::Levitation,0,crate::shulker::LEVITATION_SECS);
                self.audio.play(Sound::Hurt,0.5);
            }
        }
    }

    // Apenas o golpe que muda vida de positiva para zero entrega a
    // recompensa. Um registro derrotado carregado nunca roda sorteio.
    fn apply_shulker_player_hit(&mut self, i: usize, damage: f32, arrow: bool) {
        let Some(guard) = self.endgame.shulkers.guards.get_mut(i) else { return; };
        if !guard.hurt(damage, arrow) || guard.health > 0. { return; }
        let pos = guard.center();
        use crate::item::ITEM_SHULKER_SHELL;
        use crate::vanilla_loot::{LootContext, shulker_shell_fallback};
        let mut ctx = LootContext::new(guard.loot_seed(self.world.seed));
        ctx.killed_by_player = true;
        ctx.has_entity = true;
        let data = crate::vanilla_data::global();
        if let Some((data, table)) = data.and_then(|d| d.loot.shulker.as_ref().map(|t| (d, t))) {
            let stacks = data.roll_loot(table, &ctx, &self.items);
            for stack in stacks {
                self.drops.push(DroppedItem::new(stack, pos, Vec3::new(0., 2., 0.)));
            }
        } else if shulker_shell_fallback(&ctx) {
            let stack = ItemStack::new(&self.items, ITEM_SHULKER_SHELL, 1);
            self.drops.push(DroppedItem::new(stack, pos, Vec3::new(0., 2., 0.)));
        }
        self.orbs.extend(split_xp_orbs(crate::shulker::PLAYER_DEATH_XP, pos));
    }

    fn attack_shulker(&mut self,eye:Vec3,dir:Vec3)->bool {
        use crate::endgame::ray_hit_aabb;
        let sentries=&self.endgame.shulkers;
        if sentries.guards.is_empty() && sentries.bolts.is_empty() {return false;}
        let max=if self.survival.mode.is_creative() {5.} else {3.};
        let hit=sentries.guards.iter().enumerate().filter(|(_,s)|s.health>0.&&self.world.is_resident(s.pos))
            .filter_map(|(i,s)|ray_hit_aabb(s.bounds(),eye,dir,max).map(|d|(false,i,d)))
            .chain(sentries.bolts.iter().enumerate().filter_map(|(i,b)|ray_hit_aabb(b.bounds(),eye,dir,max).map(|d|(true,i,d))))
            .min_by(|a,b|a.2.total_cmp(&b.2));
        let Some((bolt,i,d))=hit else {return false;};
        if crate::raycast::raycast_collision(&self.world,eye,dir,max).is_some_and(|b|b.distance<=d)
            || nearest_mob_hit(&self.mobs,eye,dir,3.8).is_some_and(|(_,m)|m<=d)
            || self.world.item_frames().iter().any(|f|f.hit(eye,dir,d).is_some()&&f.is_supported(&self.world))
            || self.dragon_ray_hit().is_some_and(|k|k<=d) {return false;}
        self.breaking.reset();
        if self.attack_cooldown<=0. {
            self.attack_cooldown=0.4;
            if bolt { self.endgame.shulkers.bolts.swap_remove(i); }
            else {
                let damage=if self.survival.mode.is_creative() {100.}
                    else {attack_damage(self.held_stack(),&self.items)+self.survival.effects.attack_bonus()};
                self.apply_shulker_player_hit(i, damage, false);
                if self.survival.mode==GameMode::Survival {
                    crate::survival::damage_held_on_melee_hit(&mut self.survival,&self.items);
                    self.survival.add_exhaustion(0.1);
                }
            }
        }
        true
    }

    fn teleport_dragon_egg(&mut self, origin: IVec3) {
        self.egg_teleport_nonce = self.egg_teleport_nonce.wrapping_add(1);
        let Some(to) = crate::endgame::dragon_egg_destination(
            &self.world, origin, self.egg_teleport_nonce, |cp| self.streamer.is_active(cp)
        ) else { return; };
        self.world.set_block_quiet(to, crate::block::DRAGON_EGG);
        self.world.set_block_quiet(origin, crate::block::AIR);
        let edits = [origin,to];
        self.fluids.notify_external_voxel_light(&mut self.world, &edits);
        self.queue_affected_many(&edits);
        for pos in edits {
            self.redstone.notify(pos);
            self.fluids.notify(pos);
            self.pop_unsupported(pos);
        }
        self.viewmodel.trigger_swing();
    }

    fn break_tick(&mut self, dt: f32) {
        self.break_cooldown = (self.break_cooldown - dt).max(0.0);
        self.attack_cooldown = (self.attack_cooldown - dt).max(0.0);
        if !self.mouse_left || !self.grabbed || self.ui_open {
            self.egg_attack_locked = false;
            self.frame_attack_locked=false;
            self.breaking.reset();
            return;
        }
        // Mob na mira tem prioridade sobre quebrar bloco (inclusive
        // durante o cooldown do golpe: segurar o clique num zumbi não
        // quebra o bloco atrás dele entre um golpe e outro).
        let eye = self.player.eye();
        let dir = self.player.look_dir();
        if self.attack_cart(eye, dir) || self.attack_boat(eye, dir) || self.attack_horse(eye, dir) || self.attack_cod(eye, dir) {
            return;
        }
        if self.attack_shulker(eye,dir) || self.attack_ship_frame(eye,dir) { return; }
        if self.attack_phantom_qa(eye,dir) || self.attack_bee_qa(eye,dir) { return; }
        if let Some(wither_dist) = self.wither_ray_hit().filter(|d| *d <= 4.5) {
            let block_closer = raycast(&self.world, eye, dir, 6.0)
                .map(|hit| hit.distance < wither_dist)
                .unwrap_or(false);
            if !block_closer {
                self.attack_tick();
                return;
            }
        }
        if let Some((_, mob_dist)) = nearest_mob_hit(&self.mobs, eye, dir, 3.8) {
            let block_closer = raycast(&self.world, eye, dir, 6.0)
                .map(|hit| hit.distance < mob_dist)
                .unwrap_or(false);
            if !block_closer {
                self.attack_tick();
                return;
            }
        }
        if let Some(dragon_dist) = self.dragon_ray_hit().filter(|d| *d <= 4.5) {
            let block_closer = raycast(&self.world, eye, dir, 6.0)
                .map(|hit| hit.distance < dragon_dist)
                .unwrap_or(false);
            if !block_closer {
                self.attack_tick();
                return;
            }
        }
        if self.break_cooldown > 0.0 {
            self.breaking.reset();
            return;
        }
        let Some(hit) = raycast_selection(&self.world, self.player.eye(), self.player.look_dir(), 6.0)
        else {
            self.breaking.reset();
            return;
        };
        if hit.id == crate::block::DRAGON_EGG && self.survival.mode == GameMode::Survival {
            self.breaking.reset();
            if !self.egg_attack_locked {
                self.egg_attack_locked = true;
                self.teleport_dragon_egg(hit.block);
            }
            return;
        }
        let def = *self.world.registry.get(hit.id);
        let held = self.held_stack();
        if !self.breaking.advance_haste(
            hit.block,
            hit.id,
            &def,
            held,
            &self.items,
            self.survival.mode,
            dt,
            self.survival.effects.mining_multiplier(),
        ) {
            // Batida repetida enquanto quebra (espaçada, baixa).
            self.audio_dig_timer -= dt;
            if self.audio_dig_timer <= 0.0 && self.breaking.progress > 0.0 {
                self.audio_dig_timer = 0.28;
                self.play_at_block(Sound::BlockHit(material_for_block(hit.id)), hit.block);
            }
            return;
        }
        if crate::bee::HivePose::from_id(hit.id).is_some()&&held.is_some_and(|h|h.enchants.level(crate::enchant::Enchantment::SilkTouch)>0){
            // Candidata: pilha de inventário ainda não representa minecraft:bees.
            // Recusa sem destruir/duplicar uma colônia ocupada ou nível armazenado.
            if self.world.bees.hives.get(&hit.block).is_some_and(|h|h.honey>0)||self.world.bees.bees.iter().any(|b|b.hive==Some(hit.block)&&b.phase==crate::bee::Phase::Inside){
                self.breaking.reset();return;
            }
        }
        if hit.id==crate::block::SHULKER_BOX_QA {
            self.break_shulker_box(hit.block);
            self.breaking.reset();
            return;
        }
        self.play_at_block(Sound::BlockBreak(material_for_block(hit.id)), hit.block);
        self.particles.burst_break(hit.block, def.face_tile(0));
        if crate::block::is_ender_chest(hit.id) && self.ender_chest_open == Some(hit.block) {
            self.close_ui();
        }
        // Só o lado quebrado dropa seu inventário; o parceiro vira simples.
        if crate::block::is_chest(hit.id) {
            self.redstone.notify_chest_inventory(&self.world, hit.block);
            let other = crate::storage::detach_chest(&mut self.world, hit.block);
            if let Some(other) = other { self.queue_affected(other); }
            if let Some(mut chest) = self.chests.remove(&hit.block) {
                let center = Vec3::new(hit.block.x as f32 + 0.5, hit.block.y as f32 + 0.5, hit.block.z as f32 + 0.5);
                for stack in chest.take_contents() {
                    self.drops.push(DroppedItem::new(stack, center, Vec3::new(0.0, 2.0, 0.0)));
                }
            }
            if self.chest_open == Some(hit.block) || self.chest_open.is_some() && self.chest_open == other {
                self.close_ui();
            }
        }
        // Cama/porta: a outra metade some junto (drop é um só, do bloco
        // quebrado). Pistão estendido leva a cabeça; cabeça quebrada
        // recolhe a base.
        if is_bed(hit.id) {
            if let Some(other) = bed_other_half(&self.world, hit.block) {
                self.world.set_block(other, crate::block::AIR);
                self.queue_affected(other);
            }
        }
        if door_info(hit.id).is_some() {
            if let Some(other) = door_other_half(&self.world, hit.block) {
                self.world.set_block(other, crate::block::AIR);
                self.queue_affected(other);
            }
        }
        if let Some((state, facing)) = piston_info(hit.id) {
            let (dx, dz) = crate::block::facing_offset(facing);
            if state == 1 {
                let head = IVec3::new(hit.block.x + dx, hit.block.y, hit.block.z + dz);
                if piston_info(self.world.get_block(head)) == Some((2, facing)) {
                    self.world.set_block(head, crate::block::AIR);
                    self.queue_affected(head);
                }
            } else if state == 2 {
                let base = IVec3::new(hit.block.x - dx, hit.block.y, hit.block.z - dz);
                if piston_info(self.world.get_block(base)) == Some((1, facing)) {
                    self.world.set_block(base, crate::block::piston_block(0, facing));
                    self.queue_affected(base);
                }
            }
        }
        // Fornalha quebrada dropa o conteúdo e o XP guardado.
        if FurnaceKind::from_block(hit.id).is_some() {
            if let Some(mut furnace) = self.furnaces.remove(&hit.block) {
                let center = Vec3::new(hit.block.x as f32 + 0.5, hit.block.y as f32 + 0.5, hit.block.z as f32 + 0.5);
                for stack in furnace.take_contents() {
                    self.drops.push(DroppedItem::new(stack, center, Vec3::new(0.0, 2.0, 0.0)));
                }
                let xp = furnace.claim_player_xp(
                    self.world.seed, hit.block, &mut self.survival.use_counter,
                );
                self.orbs.extend(split_xp_orbs(xp, center));
            }
            if self.furnace_open == Some(hit.block) {
                self.close_ui();
            }
        }
        // Mesa de encantamento/bigorna quebradas dropam o conteúdo.
        if hit.id == ENCHANTING_TABLE {
            if let Some(mut state) = self.enchanting.remove(&hit.block) {
                let center = Vec3::new(hit.block.x as f32 + 0.5, hit.block.y as f32 + 0.5, hit.block.z as f32 + 0.5);
                for stack in state.take_contents() {
                    self.drops.push(DroppedItem::new(stack, center, Vec3::new(0.0, 2.0, 0.0)));
                }
            }
            if self.enchant_open == Some(hit.block) {
                self.close_ui();
            }
        }
        if is_anvil(hit.id) {
            if let Some(mut state) = self.anvils.remove(&hit.block) {
                let center = Vec3::new(hit.block.x as f32 + 0.5, hit.block.y as f32 + 0.5, hit.block.z as f32 + 0.5);
                for stack in state.take_contents() {
                    self.drops.push(DroppedItem::new(stack, center, Vec3::new(0.0, 2.0, 0.0)));
                }
            }
            if self.anvil_open == Some(hit.block) {
                self.close_ui();
            }
        }
        // Suporte de poções quebrado dropa ingrediente, combustível e
        // garrafas (carga restante se perde, como no clássico).
        if hit.id == crate::block::BREWING_STAND {
            if let Some(mut state) = self.brewing.remove(&hit.block) {
                let center = Vec3::new(hit.block.x as f32 + 0.5, hit.block.y as f32 + 0.5, hit.block.z as f32 + 0.5);
                for stack in state.take_contents() {
                    self.drops.push(DroppedItem::new(stack, center, Vec3::new(0.0, 2.0, 0.0)));
                }
            }
            if self.brewing_open == Some(hit.block) {
                self.close_ui();
            }
        }
        if hit.id == crate::block::BEACON {
            self.beacons.remove(&hit.block);
        }
        // Máquina/conduíte quebrados dropam o conteúdo; máquina de
        // média voltagem dropa o item dela (não o comum do bloco).
        let mut machine_drop_item = None;
        if is_machine(hit.id) {
            if let Some(mut machine) = self.tech.machines.remove(&hit.block) {
                machine_drop_item = Some(machine.kind.item(machine.tier));
                let center = Vec3::new(hit.block.x as f32 + 0.5, hit.block.y as f32 + 0.5, hit.block.z as f32 + 0.5);
                for stack in machine.take_contents() {
                    self.drops.push(DroppedItem::new(stack, center, Vec3::new(0.0, 2.0, 0.0)));
                }
            }
            if self.machine_open == Some(hit.block) {
                self.close_ui();
            }
        }
        if conduit_tier(hit.id).is_some() {
            if let Some(mut conduit) = self.tech.conduits.remove(&hit.block) {
                let center = Vec3::new(hit.block.x as f32 + 0.5, hit.block.y as f32 + 0.5, hit.block.z as f32 + 0.5);
                for stack in conduit.take_contents() {
                    self.drops.push(DroppedItem::new(stack, center, Vec3::new(0.0, 2.0, 0.0)));
                }
            }
        }
        // Dispositivo digital quebrado dropa o conteúdo (drive: itens
        // + células; CPU: reservado do trabalho; interface: buffer).
        if is_digital_device(hit.id) {
            let center = Vec3::new(hit.block.x as f32 + 0.5, hit.block.y as f32 + 0.5, hit.block.z as f32 + 0.5);
            for stack in self.tech.digital.remove_block(hit.block, &self.items) {
                self.drops.push(DroppedItem::new(stack, center, Vec3::new(0.0, 2.0, 0.0)));
            }
            if self.terminal_open == Some(hit.block) || self.cpu_open == Some(hit.block) {
                self.close_ui();
            }
        }
        // Peça cinética quebrada dropa o conteúdo (entrada/saída da
        // máquina, itens da correia, buffer do funil).
        if is_kinetic_block(hit.id) {
            let center = Vec3::new(hit.block.x as f32 + 0.5, hit.block.y as f32 + 0.5, hit.block.z as f32 + 0.5);
            for stack in self.tech.kinetic.remove_block(hit.block) {
                self.drops.push(DroppedItem::new(stack, center, Vec3::new(0.0, 2.0, 0.0)));
            }
        }
        self.world.set_block(hit.block, crate::block::AIR);
        if hit.id == crate::block::END_CRYSTAL {
            self.on_end_crystal_destroyed(hit.block);
        }
        // Quebrar a moldura apaga o portal.
        for cell in extinguish_broken_portals(&mut self.world, hit.block) {
            self.queue_affected(cell);
        }
        if crate::block::detector_rail_state(hit.id).is_some() {
            self.carts.refresh_detector_cell(&self.world, hit.block);
        }
        if crate::campfire::is_campfire(hit.id) {
            self.drop_campfire_contents(hit.block);
        }
        self.queue_affected(hit.block);
        self.redstone.notify(hit.block);
        self.fluids.notify(hit.block);
        if self.survival.mode.is_creative() {
            self.break_cooldown = 0.2; // respiro entre blocos no criativo
        }
        if self.survival.mode == GameMode::Survival {
            // Máquina tech/cinética/digital: item próprio sempre.
            // Resto: loot table vanilla convertida ou tabela
            // própria completa (cultura/folhas/grama inclusos).
            if let Some(item) = machine_drop_item {
                self.drops.push(DroppedItem::from_block(
                    ItemStack::new(&self.items, item, 1),
                    hit.block,
                ));
            } else {
                for stack in
                    block_drops(hit.id, &def, hit.block, held, &self.items, None, true)
                {
                    self.drops.push(DroppedItem::from_block(stack, hit.block));
                }
            }
            let silk = held
                .map(|s| s.enchants.level(crate::enchant::Enchantment::SilkTouch))
                .unwrap_or(0)
                > 0;
            // XP direto de minério de gema sai em orbes (Toque Suave não dá).
            let xp = if silk { 0 } else { block_xp_drop(&def, hit.block, held, &self.items) };
            if xp > 0 {
                let center = Vec3::new(hit.block.x as f32 + 0.5, hit.block.y as f32 + 0.5, hit.block.z as f32 + 0.5);
                self.orbs.extend(split_xp_orbs(xp, center));
            }
            damage_held_tool(&mut self.survival, &self.items);
            self.survival.add_exhaustion(0.005);
        }
        if crate::block::is_stone_plate(hit.id) { self.redstone.notify_stone_plate(hit.block); }
        if hit.id==crate::block::CHORUS_STEM {
            // Se o caule era apoio lateral de uma flor fora do chunk,
            // verifique quando ela voltar; não crie chunk para consultá-la.
            for offset in crate::farming::CHORUS_NEIGHBORS {
                let p=hit.block+offset;
                if !self.world.is_resident(p) { self.check_chorus_flower(p,true); }
            }
        }
        self.check_chorus_neighbors(hit.block);
        self.pop_unsupported(hit.block);
    }

    fn bucket_aimed_source(&self) -> Option<crate::bucket::FluidSource> {
        crate::bucket::source_in_sight(&self.world, self.player.eye(), self.player.look_dir())
    }

    fn apply_bucket_action(&mut self, action: crate::bucket::BucketAction) -> bool {
        let Some(result) = crate::bucket::use_selected(
            &mut self.world, &mut self.survival.inventory, &self.items,
            self.survival.mode, action,
        ) else { return false };
        if let Some(pos) = result.changed {
            self.queue_affected(pos);
            self.fluids.notify(pos);
            self.redstone.notify(pos);
        }
        if let Some(stack) = result.overflow {
            self.drop_stack(stack, 0.0);
        }
        if let Some((sound, pos)) = result.sound { self.play_at_block(sound, pos); }
        if result.evaporated {
            println!("A água evaporou na dimensão infernal.");
        }
        true
    }

    fn use_bucket(&mut self, hit: Option<crate::raycast::RayHit>) -> bool {
        use crate::bucket::BucketAction;
        let Some(held) = self.held_stack() else { return false };
        if held.item == ITEM_WATER_BUCKET && self.capture_cod() { return true; }
        match held.item {
            crate::item::ITEM_COD_BUCKET => self.release_cod(hit),
            ITEM_BUCKET => {
                let pos = hit
                    .filter(|h| crate::block::cauldron_level(h.id).is_some())
                    .map(|h| h.block)
                    .or_else(|| self.bucket_aimed_source().map(|s| s.pos));
                pos.is_some_and(|pos| self.apply_bucket_action(BucketAction::Collect(pos)))
            }
            ITEM_WATER_BUCKET | ITEM_LAVA_BUCKET => {
                let pos = match hit {
                    Some(h) if held.item == ITEM_WATER_BUCKET && crate::block::cauldron_level(h.id).is_some() => Some(h.block),
                    Some(h) => Some(h.place_pos()),
                    None => self.bucket_aimed_source().map(|s| s.pos),
                };
                pos.is_some_and(|pos| self.apply_bucket_action(BucketAction::Pour(pos)))
            }
            _ => false,
        }
    }

    fn bottle_dragon_breath(&mut self) -> bool {
        use crate::item::ITEM_DRAGON_BREATH;
        if self.world.dimension != Dimension::Final
            || self.held_stack().map(|s| s.item) != Some(ITEM_GLASS_BOTTLE)
            || !self.endgame.dragon_breath.bottle(self.player.aabb()) {
            return false;
        }
        let full = ItemStack::new(&self.items, ITEM_DRAGON_BREATH, 1);
        let slot = self.survival.inventory.selected;
        if self.survival.mode == GameMode::Survival {
            self.survival.inventory.consume_from(slot, 1);
            if self.survival.inventory.slots[slot].is_none() {
                self.survival.inventory.slots[slot] = Some(full);
            } else if let Some(left) = self.survival.inventory.add(full, &self.items) {
                self.drop_stack(left, 0.0);
            }
        } else if self.survival.inventory.count_item(ITEM_DRAGON_BREATH) == 0 {
            let _ = self.survival.inventory.add(full, &self.items);
        }
        self.audio.play(Sound::UiClick, 0.75);
        true
    }

    fn fill_bottle(&mut self, hit: Option<crate::raycast::RayHit>) -> bool {
        use crate::bucket::BucketAction;
        if self.held_stack().map(|st| st.item) != Some(ITEM_GLASS_BOTTLE) {
            return false;
        }
        let pos = hit
            .filter(|h| crate::block::cauldron_level(h.id).is_some())
            .map(|h| h.block)
            .or_else(|| self.bucket_aimed_source().map(|s| s.pos));
        pos.is_some_and(|pos| self.apply_bucket_action(BucketAction::FillBottle(pos)))
    }

    /// Poção na mão: arremessável voa como projétil; de beber começa
    /// o gole cronometrado (conclui em `drink_tick`).
    fn use_potion(&mut self) -> bool {
        let Some(held) = self.held_stack() else { return false };
        let Some(spec) = potion_spec(held.item) else { return false };
        if spec.splash {
            let eye = self.player.eye();
            let dir = self.player.look_dir();
            self.endgame.projectiles.push(Projectile::splash(
                eye + dir * 0.6,
                dir * 18.0 + Vec3::new(0.0, 2.0, 0.0),
                held.item,
            ));
            if self.survival.mode == GameMode::Survival {
                let slot = self.survival.inventory.selected;
                self.survival.inventory.consume_from(slot, 1);
            }
            return true;
        }
        if self.drink.is_none() {
            let slot = self.survival.inventory.selected;
            self.drink = Some((slot, held.item, DRINK_SECS));
            println!("Bebendo {}...", spec.name());
        }
        true
    }

    /// Avança o gole: soltar o botão, trocar de slot/item ou abrir
    /// tela cancela sem consumir; concluir aplica o efeito e devolve
    /// a garrafa vazia (criativo não consome nem duplica garrafa).
    fn drink_tick(&mut self, dt: f32) {
        let Some((slot, item, remaining)) = self.drink else { return };
        let still_holding = self.mouse_right
            && self.grabbed
            && !self.ui_open
            && self.survival.inventory.selected == slot
            && self.survival.inventory.slots[slot].map(|st| st.item) == Some(item);
        if !still_holding {
            self.drink = None;
            return;
        }
        let remaining = remaining - dt;
        if remaining > 0.0 {
            self.drink = Some((slot, item, remaining));
            return;
        }
        self.drink = None;
        let made=self.advancement_session.is_some().then(||self.survival.inventory.slots[slot]).flatten();
        if item == crate::item::ITEM_MILK_BUCKET {
            if crate::milk::finish_drinking(&mut self.survival, &self.items)
                == crate::milk::BucketUse::Applied
            {
                self.audio.play(Sound::Eat, 0.8);
                if let Some(stack)=made.as_ref(){self.observe_qa_advancement(crate::advancement::Event::Consumed(stack));}
            }
            return;
        }
        if item==crate::item::ITEM_HONEY_BOTTLE{
            if self.survival.mode==GameMode::Survival{
                self.survival.inventory.consume_from(slot,1);
                self.survival.hunger=(self.survival.hunger+6.).min(20.);
                self.survival.saturation=(self.survival.saturation+1.2).min(self.survival.hunger);
                let empty=ItemStack::new(&self.items,ITEM_GLASS_BOTTLE,1);
                if self.survival.inventory.slots[slot].is_none(){self.survival.inventory.slots[slot]=Some(empty);}
                else if let Some(left)=self.survival.inventory.add(empty,&self.items){self.drop_stack(left,0.);}
            }
            self.survival.effects.remove(crate::alchemy::EffectKind::Poison);
            self.audio.play(Sound::Eat,0.8);
            if let Some(stack)=made.as_ref(){self.observe_qa_advancement(crate::advancement::Event::Consumed(stack));}
            return;
        }
        let Some(spec) = potion_spec(item) else { return };
        apply_potion_to_player(&mut self.survival, spec, 1.0);
        self.audio.play(Sound::Eat, 0.8);
        if self.survival.mode == GameMode::Survival {
            self.survival.inventory.consume_from(slot, 1);
            let empty = ItemStack::new(&self.items, ITEM_GLASS_BOTTLE, 1);
            if self.survival.inventory.slots[slot].is_none() {
                self.survival.inventory.slots[slot] = Some(empty);
            } else if let Some(leftover) = self.survival.inventory.add(empty, &self.items) {
                self.drop_stack(leftover, 0.0);
            }
        }
        if let Some(stack)=made.as_ref(){self.observe_qa_advancement(crate::advancement::Event::Consumed(stack));}
        match spec.kind {
            PotionKind::Water => println!("Bebeu agua."),
            PotionKind::Awkward => println!("Pocao estranha: sem efeito (e base para alquimia)."),
            PotionKind::Effect(kind) => {
                println!("Efeito ativo: {} ({}).", kind.name(), spec.name())
            }
        }
    }

    /// Arremessável quebrou em `center`: aplica no jogador e nos mobs
    /// dentro do raio, com força caindo pela distância. Mob que morre
    /// do efeito instantâneo dropa o loot normalmente.
    fn splash_impact(&mut self, center: Vec3, item: crate::item::ItemId) {
        let Some(spec) = potion_spec(item) else { return };
        self.audio.play(Sound::UiClick, 0.9);
        if self.survival.mode == GameMode::Survival && !self.survival.is_dead() {
            let player_center = self.player.pos + Vec3::new(0.0, 0.9, 0.0);
            let dist = (player_center - center).length();
            if dist <= SPLASH_RADIUS {
                apply_potion_to_player(&mut self.survival, spec, splash_factor(dist));
            }
        }
        let boss_death = self.wither.as_mut().and_then(|boss| {
            let factor = splash_factor((boss.pos - center).length());
            apply_potion_to_wither(boss, spec, factor).then_some(boss.pos)
        });
        if let Some(pos) = boss_death {
            self.on_wither_death(pos);
        }
        // Índices de trás para frente: remover morto não desloca os
        // que ainda faltam aplicar.
        let mut targets = splash_targets(center, &self.mobs);
        targets.sort_by_key(|(index, _)| std::cmp::Reverse(*index));
        for (index, factor) in targets {
            if index >= self.mobs.len() {
                continue;
            }
            let died = apply_potion_to_mob(&mut self.mobs[index], spec, factor);
            if died {
                let mob = self.mobs.remove(index);
                let (kind, pos) = (mob.kind, mob.pos);
                self.mob_loot(kind, pos, Some(mob), true);
            }
        }
        println!("Pocao arremessavel quebrou: {}.", spec.name());
    }

    /// Botão direito: bancada/fornalha/baú abrem a tela; cama dorme;
    /// porta/alavanca/botão alternam; item de bloco coloca (consome no
    /// survival); comida mirando o ar come. Control força colocar bloco
    /// encostado num bloco interativo.
    fn fishing_context(&self) -> crate::fishing::Context {
        crate::fishing::Context {
            epoch: self.stream_epoch,
            actor: self.player.pos,
            rod_held: self.held_stack().is_some_and(|st| st.item == crate::item::ITEM_FISHING_ROD),
        }
    }

    fn use_fishing_rod(&mut self, eye: Vec3, dir: Vec3) {
        use crate::fishing::Reel;
        let ctx = self.fishing_context();
        if self.fishing.bobber().is_none() {
            if self.fishing.cast(ctx, eye, dir).is_ok() {
                self.fish_acc = 0.0;
                self.fishing_use_elapsed = Some(0.0);
            }
            return;
        }
        let fish = crate::vanilla_data::global().and_then(|data| data.loot.fishing_fish.as_ref());
        let result = self.fishing.reel_with_fish(ctx, |p| crate::fishing::world_cell(&self.world, p), fish);
        if matches!(result, Reel::Empty | Reel::Caught(_)) {
            self.fishing_use_elapsed = Some(0.0);
        }
        let Reel::Caught(catch) = result else { return };
        if let Some(award) = crate::fishing::award_catch_report(catch,&mut self.survival,&self.items) {
            if let Some(left)=award.leftover{
                self.drops.push(crate::drops::DroppedItem::new(left, self.player.pos + Vec3::new(0.,0.6,0.), Vec3::ZERO));
            }
            self.observe_qa_advancement(crate::advancement::Event::FishingCaught(&award.reward));
        }
    }

    fn tick_fishing(&mut self, dt: f32) {
        if self.fishing.bobber().is_none() && self.fishing_use_elapsed.is_none() {
            return;
        }
        let ctx = self.fishing_context();
        if !ctx.rod_held {
            self.fishing_use_elapsed = None;
        } else if let Some(elapsed) = self.fishing_use_elapsed {
            let next = elapsed + dt.clamp(0.0, 0.1);
            self.fishing_use_elapsed = (next < crate::anim::SWING_DURATION).then_some(next);
        }
        if self.fishing.bobber().is_none() { return; }
        if !ctx.rod_held {
            self.fishing.cancel();
            self.fish_acc = 0.0;
            return;
        }
        self.fish_acc += dt.clamp(0.0,0.1);
        for _ in 0..3 {
            if self.fish_acc < crate::fishing::TICK_SECS { break; }
            self.fish_acc -= crate::fishing::TICK_SECS;
            self.fishing.tick(ctx, |p| crate::fishing::world_cell(&self.world,p));
        }
    }

    fn pick_look_block(&mut self) -> bool {
        if self.screen!=ShellScreen::Playing || self.ui_open || self.survival.is_dead() {
            return false;
        }
        let creative=self.survival.mode.is_creative();
        let reach=if creative { 5.0 } else { 4.5 };
        let Some(hit)=crate::raycast::raycast_selection(
            &self.world,self.player.eye(),self.player.look_dir(),reach,
        ) else { return false; };
        let Some(item)=self.items.pick_item_for_block(hit.id) else { return false; };
        let stack=ItemStack::new(&self.items,item,1);
        self.survival.inventory.pick_block(stack,creative)
    }

    fn use_right(&mut self, initial_click: bool) {
        let eye = self.player.eye();
        let dir = self.player.look_dir();
        #[cfg(feature = "qa-cat-arena")]
        if initial_click && self.use_cat_qa(eye, dir) { return; }
        if initial_click && self.bottle_dragon_breath() { return; }
        if initial_click && (self.use_horse(eye, dir) || self.use_cart(eye, dir) || self.use_boat(eye, dir)) {
            return;
        }
        if initial_click&&self.feed_bee_qa(eye,dir){return;}
        if self.use_item_frame(eye,dir,initial_click){return;}
        let hit = raycast(&self.world, eye, dir, 6.0);
        // Control = agachar e modificador de mundo (forcar bloco,
        // filtro, tirar celula); sem Control o clique abre
        // comercio/tela. Ver crate::keys.
        let sneaking = sneak_pressed(self.mod_keys());
        if let Some(block)=hit.filter(|h|crate::sign::SignPose::from_id(h.id).is_some()){
            if !sneaking {
                if initial_click{
                    let pose=crate::sign::SignPose::from_id(block.id).unwrap();
                    self.open_sign(block.block,pose.side(block.block,eye));
                }
                return;
            }
        }
        if self.held_stack().is_some_and(|s|s.item==crate::item::ITEM_OAK_SIGN){
            if initial_click{
                if let Some(target)=hit.filter(|h|h.distance<=if self.survival.mode.is_creative(){5.}else{4.5}){
                    if let Some(pose)=crate::sign::SignPose::from_click(target.normal,self.player.yaw){
                        let at=target.place_pos();
                        if self.world.place_sign(at,pose){
                            if self.survival.mode==GameMode::Survival{
                                self.survival.inventory.consume_from(self.survival.inventory.selected,1);
                            }
                            self.queue_affected(at);self.redstone.notify(at);self.fluids.notify(at);
                            self.play_at_block(Sound::BlockPlace(material_for_block(pose.id())),at);
                            self.open_sign(at,0);
                        }
                    }
                }
            }
            return;
        }
        if let Some(h)=hit.filter(|h|crate::bee::HivePose::from_id(h.id).is_some()){
            if self.held_stack().is_some_and(|st|matches!(st.item,crate::item::ITEM_SHEARS|ITEM_GLASS_BOTTLE)){
                if initial_click{self.harvest_hive_qa(h.block);}
                return;
            }
        }
        if self.held_stack().is_some_and(|st|st.item==crate::item::ITEM_HONEY_BOTTLE){
            if initial_click&&self.drink.is_none(){self.drink=Some((self.survival.inventory.selected,crate::item::ITEM_HONEY_BOTTLE,2.0));}
            return;
        }
        if let Some(block) = hit.filter(|h|h.id==crate::block::HOPPER && !sneaking && self.shulker_session.is_some()) {
            if initial_click {self.open_hopper_qa(block.block);}
            return;
        }
        if let Some(block) = hit.filter(|h|h.id==crate::block::SHULKER_BOX_QA) {
            if !sneaking {
                if initial_click { self.open_shulker_box(block.block); }
                return;
            }
        }
        if self.held_stack().is_some_and(|s|s.item==crate::item::ITEM_SHULKER_BOX) {
            if initial_click {
                if let Some(target)=hit { self.place_shulker_box(target.place_pos()); }
            }
            return;
        }
        if let Some(egg) = hit.filter(|h| h.id == crate::block::DRAGON_EGG) {
            if !sneaking || (self.held_stack().is_none() && self.survival.offhand().is_none()) {
                if initial_click { self.teleport_dragon_egg(egg.block); }
                return;
            }
        }
        // Foguete de papel: só gasta planando com élitros (empurrão na
        // direção do olhar); fora do planar, avisa sem consumir.
        if initial_click && self.held_stack().map(|st| st.item) == Some(ITEM_FIREWORK_ROCKET) {
            if self.player.gliding {
                self.player.rocket_timer = ROCKET_BOOST_SECS;
                if self.survival.mode == GameMode::Survival {
                    let slot = self.survival.inventory.selected;
                    self.survival.inventory.consume_from(slot, 1);
                }
                self.audio.play(Sound::Explosion, 0.35);
                println!("Foguete de papel: empurrao!");
            } else {
                println!("Foguete de papel so funciona planando com elitros no peito (pule no ar e aperte pulo de novo para abrir as asas).");
            }
            return;
        }
        // Olho do vazio: mirando moldura vazia encaixa (abaixo); em
        // qualquer outro lugar do principal, joga o olho e ele voa na
        // direção da fortaleza mais perto e cai como item de volta.
        if initial_click && self.held_stack().map(|st| st.item) == Some(ITEM_EYE_OF_ENDER) {
            let aiming_frame = hit.map(|h| h.id) == Some(crate::block::FINAL_FRAME);
            if !aiming_frame {
                if self.world.dimension != Dimension::Overworld {
                    println!("O olho do vazio so localiza a fortaleza no mundo principal (F3 mostra a dica da dimensao atual).");
                    return;
                }
                let (target, _) = nearest_stronghold(self.base_seed, self.player.pos);
                let vel = eye_throw_velocity(self.player.pos, target);
                self.endgame.projectiles.push(Projectile::new(
                    ProjectileKind::Eye,
                    eye + dir * 0.6,
                    vel,
                    0.0,
                ));
                if self.survival.mode == GameMode::Survival {
                    let slot = self.survival.inventory.selected;
                    self.survival.inventory.consume_from(slot, 1);
                }
                println!("Olho jogado: siga o voo dele. Fortaleza: {}", locator_hint(self.player.pos, target));
                return;
            }
        }
        // Pérola do vazio jogada: teleporta ao bater (dano de queda do
        // teleporte contido: 2 de vida no survival).
        if initial_click && self.held_stack().map(|st| st.item) == Some(ITEM_ENDER_PEARL) {
            let mut pearl=Projectile::new(ProjectileKind::Pearl,eye+dir*0.6,
                dir*18.0+Vec3::new(0.,2.,0.),0.);
            pearl.creative_owner=self.survival.mode.is_creative();
            self.endgame.projectiles.push(pearl);
            if self.survival.mode == GameMode::Survival {
                let slot = self.survival.inventory.selected;
                self.survival.inventory.consume_from(slot, 1);
            }
            return;
        }
        if initial_click && self.held_stack().is_some_and(|held| held.item == crate::item::ITEM_EGG) {
            let mut egg=Projectile::new(ProjectileKind::Egg,eye+dir*0.35,dir*18.0,0.0);
            egg.creative_owner=self.survival.mode.is_creative();
            self.egg_nonce=self.egg_nonce.wrapping_add(1);
            egg.egg_roll=crate::eggs::hatch_roll(self.base_seed,self.egg_nonce);
            self.endgame.projectiles.push(egg);
            if self.survival.mode == GameMode::Survival {
                self.survival.inventory.consume_from(self.survival.inventory.selected,1);
            }
            return;
        }
        // Recolher a vara já lançada tem prioridade. Um lance novo,
        // abaixo, ainda respeita as interações normais de bloco.
        if initial_click
            && self.held_stack().is_some_and(|st| st.item == crate::item::ITEM_FISHING_ROD)
            && self.fishing.bobber().is_some()
        {
            self.use_fishing_rod(eye, dir);
            return;
        }
        // Aldeão na mira abre o comércio (clique inicial, sem Control;
        // Control força colocar bloco). Parede na frente bloqueia, como
        // no golpe corpo a corpo.
        if initial_click && !sneaking {
            let regular = nearest_mob_hit(&self.mobs, eye, dir, 4.0);
            let obstruction = hit.map_or(4.0, |h| h.distance.min(4.0));
            let target = if regular.is_some_and(|(_, d)| d <= obstruction)
                || !self.held_stack().is_some_and(|st| {
                    matches!(st.item, crate::item::ITEM_BUCKET | crate::item::ITEM_WHEAT)
                })
            {
                regular
            } else {
                // Só quando não há entidade visível na seleção normal. Um
                // topo de cabeça não rouba o clique de outra na frente.
                let mut visible = None;
                let time = self.start.elapsed().as_secs_f32();
                for (index, mob) in self.mobs.iter().enumerate() {
                    if mob.kind != MobKind::Cow || mob.is_juvenile()
                        || mob.health <= 0.0 || mob.eco_id.is_some() {
                        continue;
                    }
                    if let Some(dist) = crate::mob_model::ray_hit_cow_visible(
                        mob, eye, dir, visible.map_or(obstruction, |(_, d)| d), time,
                    ) {
                        if hit.is_none_or(|h| dist < h.distance) {
                            visible = Some((index, dist));
                        }
                    }
                }
                visible.or(regular)
            };
            if let Some((index, dist)) = target {
                let block_closer = hit.map(|h| h.distance < dist).unwrap_or(false);
                if !block_closer && self.eco.is_none() && self.mobs[index].kind == MobKind::Sheep
                    && self.held_stack().is_some_and(|item| crate::dye_palette::DyeColor::from_dye(item.item).is_some())
                {
                    let has_space = self.mobs[index].farm_kept
                        || self.mobs.iter().filter(|m| m.farm_kept).count() < crate::farm_save::CAP;
                    if has_space && crate::shearing::dye_held(&mut self.mobs[index], &mut self.survival) {
                        self.farm_active = true;
                        self.audio.play(Sound::UiClick, 0.6);
                    }
                    return;
                }
                if !block_closer && self.eco.is_none() && self.mobs[index].kind == MobKind::Sheep
                    && self.held_stack().is_some_and(|item| item.item == crate::item::ITEM_SHEARS)
                {
                    let has_space = self.mobs[index].farm_kept
                        || self.mobs.iter().filter(|m| m.farm_kept).count() < crate::farm_save::CAP;
                    if has_space {
                        let mob = &mut self.mobs[index];
                        if let Some(cut) = crate::shearing::shear_held(mob, &mut self.survival, &self.items) {
                            mob.farm_kept = true;
                            self.drops.push(DroppedItem::new(
                                cut.wool, mob.pos + Vec3::new(0.0, 0.6, 0.0),
                                Vec3::new(0.0, 2.0, 0.0),
                            ));
                        }
                    }
                    return;
                }
                if !block_closer && self.mobs[index].kind == MobKind::Cow
                    && self.held_stack().is_some_and(|st| st.item == crate::item::ITEM_BUCKET)
                {
                    let cow = &self.mobs[index];
                    if cow.health > 0.0 && !cow.is_juvenile() && cow.eco_id.is_none() {
                        match crate::milk::collect(&mut self.survival, &self.items) {
                            crate::milk::BucketUse::Drop(item) => self.drop_stack(item, 0.0),
                            crate::milk::BucketUse::Applied => self.audio.play(Sound::UiClick, 0.6),
                            crate::milk::BucketUse::Rejected => {},
                        }
                    }
                    return;
                }
                if !block_closer && self.eco.is_none() {
                    if let Some(stack) = self.held_stack() {
                        let mob = &self.mobs[index];
                        if crate::breeding::accepts_food(mob.kind, stack.item) {
                            let has_space = mob.farm_kept
                                || self.mobs.iter().filter(|m| m.farm_kept).count()
                                    < crate::farm_save::CAP;
                            if has_space && crate::breeding::feed_with_hearts(
                                &mut self.mobs[index], stack.item, self.farm_clock, &mut self.particles
                            ) {
                                self.farm_active = true;
                                if self.survival.mode == GameMode::Survival {
                                    let slot = self.survival.inventory.selected;
                                    self.survival.inventory.consume_from(slot, 1);
                                }
                            }
                            return;
                        }
                    }
                }
                if !block_closer && self.mobs[index].kind == MobKind::Villager {
                    let id = self.mobs[index].id;
                    self.open_trade(id);
                    return;
                }
            }
        }
        // Entidades acima e recipientes abaixo conservam a mira
        // anterior. Só refina o raio de seleção se ele terminou na
        // célula do alçapão; o caso normal não faz um segundo DDA.
        let hit = if hit.is_some_and(|h| crate::block::is_trapdoor(h.id))
            && !matches!(self.held_stack().map(|s| s.item),
                Some(ITEM_BUCKET | ITEM_WATER_BUCKET | ITEM_LAVA_BUCKET | crate::item::ITEM_COD_BUCKET
                    | ITEM_GLASS_BOTTLE | crate::item::ITEM_WATER_BOTTLE)) {
            raycast_selection(&self.world, eye, dir, 6.0)
        } else { hit };
        if let Some(hit) = hit {
            if initial_click && !sneaking && crate::campfire::is_campfire(hit.id)
                && self.use_campfire(hit.block) { return; }
            if initial_click && !sneaking
                && self.held_stack().is_some_and(|item| item.item == crate::item::ITEM_BONE_MEAL)
            {
                use crate::farming::{apply_bone_meal, BoneMealResult};
                let growth = apply_bone_meal(&mut self.world, hit.block, &mut self.farm_rng);
                if growth.consumes() {
                    if self.survival.mode == GameMode::Survival {
                        self.survival.inventory.consume_from(self.survival.inventory.selected, 1);
                    }
                    self.particles.burst_place(hit.block, crate::texture::TILE_LEAVES);
                    self.viewmodel.trigger_swing();
                    if let BoneMealResult::Grew(changed) = growth {
                        self.queue_affected_many(&changed);
                        for pos in changed {
                            self.redstone.notify(pos);
                            self.fluids.notify(pos);
                        }
                    }
                }
                return;
            }
            if !sneaking && crate::block::cake_bites(hit.id).is_some() {
                if initial_click && crate::cake::eat(&mut self.world, &mut self.survival, hit.block) {
                    self.queue_affected(hit.block);
                    self.redstone.notify(hit.block);
                    self.fluids.notify(hit.block);
                    self.audio.play(Sound::Eat, 0.8);
                }
                return;
            }
            // Olho na moldura vazia do portal final: encaixa; com 12 o
            // portal ativa. Control força colocar bloco encostado.
            if initial_click
                && !sneaking
                && hit.id == crate::block::FINAL_FRAME
                && self.held_stack().map(|st| st.item) == Some(ITEM_EYE_OF_ENDER)
            {
                if let Some(outcome) = insert_eye(&mut self.world, hit.block) {
                    self.queue_affected(hit.block);
                    for dz in -2..=2 {
                        for dx in -2..=2 {
                            self.queue_affected(IVec3::new(
                                hit.block.x + dx,
                                hit.block.y,
                                hit.block.z + dz,
                            ));
                        }
                    }
                    if self.survival.mode == GameMode::Survival {
                        let slot = self.survival.inventory.selected;
                        self.survival.inventory.consume_from(slot, 1);
                    }
                    if outcome.activated {
                        println!("Portal final ativado! Pule dentro dele para viajar.");
                    } else {
                        println!("Olho encaixado: {}/12.", outcome.eyes);
                    }
                } else {
                    println!("Esta moldura nao faz parte de um anel de portal final valido.");
                }
                return;
            }
            // Conduíte: botão direito gira o modo da face clicada;
            // Control+botão direito define o filtro da face como o item
            // da mão (mão vazia limpa o filtro).
            if initial_click && conduit_tier(hit.id).is_some() {
                let Some(face) = face_index(hit.normal) else { return };
                self.tech.ensure_conduit(hit.block);
                let held_item = self.held_stack().map(|stack| stack.item);
                if let Some(conduit) = self.tech.conduits.get_mut(&hit.block) {
                    if sneaking {
                        conduit.faces[face].filter = held_item;
                        match conduit.faces[face].filter {
                            Some(item) => println!(
                                "Conduite: filtro da face = {}",
                                self.items
                                    .get(item)
                                    .map(|d| nome_exibido(d.name))
                                    .unwrap_or("item")
                            ),
                            None => println!("Conduite: filtro da face limpo"),
                        }
                    } else {
                        conduit.faces[face].mode = conduit.faces[face].mode.next();
                        println!(
                            "Conduite: face {} (Control+botao direito = filtro)",
                            conduit.faces[face].mode.name()
                        );
                    }
                }
                return;
            }
            // Dispositivos digitais: terminal/CPU abrem tela; drive
            // encaixa célula da mão (Control tira célula vazia); interface
            // gira modo (Control define filtro); controlador mostra a
            // rede (e troca fusível com fio, como máquina). Control em
            // terminal/CPU/controlador força colocar bloco encostado.
            if initial_click && is_digital_device(hit.id) {
                let force_place = sneaking
                    && matches!(hit.id, STORAGE_TERMINAL | CRAFTING_CPU | STORAGE_CONTROLLER);
                if !force_place {
                    self.tech.ensure_digital_device(hit.block, hit.id);
                    match hit.id {
                        STORAGE_TERMINAL => self.open_terminal(hit.block),
                        CRAFTING_CPU => self.open_cpu(hit.block),
                        STORAGE_DRIVE => {
                            let held = self.held_stack();
                            if let Some(stack) = held.filter(|st| {
                                cell_tier_for_item(st.item).is_some()
                            }) {
                                let inserted = self
                                    .tech
                                    .digital
                                    .drives
                                    .get_mut(&hit.block)
                                    .map(|d| d.insert_cell_item(stack.item))
                                    .unwrap_or(false);
                                if inserted {
                                    if self.survival.mode == GameMode::Survival {
                                        let slot = self.survival.inventory.selected;
                                        self.survival.inventory.consume_from(slot, 1);
                                    }
                                    println!("Celula encaixada no drive.");
                                } else {
                                    println!("Drive cheio de celulas (maximo 8).");
                                }
                            } else if sneaking {
                                let taken = self
                                    .tech
                                    .digital
                                    .drives
                                    .get_mut(&hit.block)
                                    .and_then(|d| d.take_empty_cell());
                                match taken {
                                    Some(item) => {
                                        let stack = ItemStack::new(&self.items, item, 1);
                                        if let Some(leftover) =
                                            self.survival.inventory.add(stack, &self.items)
                                        {
                                            self.drop_stack(leftover, 0.0);
                                        }
                                        println!("Celula vazia retirada do drive.");
                                    }
                                    None => println!(
                                        "Nenhuma celula vazia: esvazie pelo terminal antes de tirar."
                                    ),
                                }
                            } else {
                                let (cells, used, capacity) = self
                                    .tech
                                    .digital
                                    .drives
                                    .get(&hit.block)
                                    .map(|d| (d.cells.len(), d.stored_items(), d.capacity()))
                                    .unwrap_or((0, 0, 0));
                                println!(
                                    "Drive: {cells}/8 celulas, {used}/{capacity} itens. {}",
                                    self.digital_status_text(hit.block)
                                );
                            }
                        }
                        STORAGE_INTERFACE => {
                            let held_item = self.held_stack().map(|st| st.item);
                            if let Some(interface) =
                                self.tech.digital.interfaces.get_mut(&hit.block)
                            {
                                if sneaking {
                                    interface.filter = held_item;
                                } else {
                                    interface.mode = interface.mode.next();
                                }
                                let filter_name = interface
                                    .filter
                                    .and_then(|f| self.items.get(f))
                                    .map(|d| nome_exibido(d.name))
                                    .unwrap_or("nenhum");
                                println!(
                                    "Interface: {} (filtro: {filter_name}). {}",
                                    interface.mode.name(),
                                    self.digital_status_text(hit.block)
                                );
                            }
                        }
                        _ => {
                            // Controlador: fusível + fio troca; senão status.
                            if let Some(kind) = MachineKind::from_block(hit.id) {
                                self.tech.ensure_machine(
                                    hit.block,
                                    kind,
                                    crate::tech::VoltageTier::Low,
                                );
                            }
                            let fuse_burned = self
                                .tech
                                .machines
                                .get(&hit.block)
                                .map(|m| m.fuse_burned)
                                .unwrap_or(false);
                            if fuse_burned
                                && self.held_stack().map(|st| st.item)
                                    == Some(ITEM_COPPER_WIRE)
                            {
                                if let Some(machine) =
                                    self.tech.machines.get_mut(&hit.block)
                                {
                                    machine.repair_fuse();
                                }
                                if self.survival.mode == GameMode::Survival {
                                    let slot = self.survival.inventory.selected;
                                    self.survival.inventory.consume_from(slot, 1);
                                }
                                println!("Fusivel trocado. Confira a voltagem antes de religar.");
                            } else {
                                let (energy, capacity) = self
                                    .tech
                                    .machines
                                    .get(&hit.block)
                                    .map(|m| (m.energy, m.energy_capacity()))
                                    .unwrap_or((0, 0));
                                println!(
                                    "Controlador: energia {energy}/{capacity}. {}",
                                    self.digital_status_text(hit.block)
                                );
                            }
                        }
                    }
                    return;
                }
            }
            // Cinética: manivela gira 5 s; máquina aceita o item da mão
            // (se for receita dela) ou entrega a saída com a mão vazia;
            // correia recebe a pilha da mão; o resto mostra o estado da
            // rede. Control força colocar bloco encostado.
            if initial_click && !sneaking && is_kinetic_block(hit.id) {
                self.tech.ensure_kinetic(hit.block);
                let kind = KineticKind::from_block(hit.id);
                let held = self.held_stack();
                let mut acted = false;
                if hit.id == HAND_CRANK {
                    self.tech.kinetic.crank(&self.world, hit.block);
                    println!("Manivela girando por 5 s (32 RPM, stress 96).");
                    acted = true;
                } else if let Some(kind) = kind.filter(|k| k.is_machine()) {
                    if let Some(stack) = held.filter(|st| kinetic_recipe(kind, st.item).is_some()) {
                        let consumed = self
                            .tech
                            .kinetic
                            .nodes
                            .get_mut(&hit.block)
                            .map(|node| insert_into_slot(&mut node.input, stack, &self.items))
                            .unwrap_or(0);
                        if consumed > 0 && self.survival.mode == GameMode::Survival {
                            let slot = self.survival.inventory.selected;
                            self.survival.inventory.consume_from(slot, consumed);
                        }
                        if consumed > 0 {
                            println!("Entrada da maquina cinetica: +{consumed}.");
                            acted = true;
                        }
                    }
                    if !acted && held.is_none() {
                        let output = self
                            .tech
                            .kinetic
                            .nodes
                            .get_mut(&hit.block)
                            .and_then(|node| node.output.take());
                        if let Some(stack) = output {
                            if let Some(leftover) =
                                self.survival.inventory.add(stack, &self.items)
                            {
                                self.drop_stack(leftover, 0.0);
                            }
                            println!("Saida da maquina cinetica retirada.");
                            acted = true;
                        }
                    }
                } else if kind == Some(KineticKind::Belt) {
                    if let Some(stack) = held {
                        if self.tech.kinetic.belt_insert(hit.block, stack) {
                            if self.survival.mode == GameMode::Survival {
                                let slot = self.survival.inventory.selected;
                                self.survival.inventory.consume_from(slot, stack.count);
                            }
                            println!("Item colocado na correia.");
                            acted = true;
                        } else {
                            println!("Correia cheia ou entrada ocupada.");
                            acted = true;
                        }
                    }
                }
                if !acted {
                    let name = self.world.registry.get(hit.id).name;
                    if let Some(node) = self.tech.kinetic.nodes.get(&hit.block) {
                        let state = if node.jammed {
                            "TRAVADA (fontes/engrenagens incompativeis)"
                        } else if node.overstressed {
                            "SOBRECARREGADA (stress insuficiente, rede parada)"
                        } else if node.speed_rpm != 0.0 {
                            "rodando"
                        } else {
                            "parada (sem fonte)"
                        };
                        println!(
                            "{name}: {:.0} RPM, stress {}/{} da rede, {state}. Control+botao direito coloca bloco encostado.",
                            node.speed_rpm, node.stress_used, node.stress_capacity
                        );
                    }
                }
                return;
            }
            if initial_click && !sneaking {
                if is_machine(hit.id) {
                    if let Some(kind) = MachineKind::from_block(hit.id) {
                        self.tech.ensure_machine(
                            hit.block,
                            kind,
                            crate::tech::VoltageTier::Low,
                        );
                    }
                    let fuse_burned = self
                        .tech
                        .machines
                        .get(&hit.block)
                        .map(|m| m.fuse_burned)
                        .unwrap_or(false);
                    // Fusível queimado + fio de cobre na mão: troca o
                    // fusível em vez de abrir a tela.
                    if fuse_burned
                        && self.held_stack().map(|stack| stack.item)
                            == Some(ITEM_COPPER_WIRE)
                    {
                        if let Some(machine) = self.tech.machines.get_mut(&hit.block) {
                            machine.repair_fuse();
                        }
                        if self.survival.mode == GameMode::Survival {
                            let slot = self.survival.inventory.selected;
                            self.survival.inventory.consume_from(slot, 1);
                        }
                        println!("Fusivel trocado. Confira a voltagem antes de religar.");
                        return;
                    }
                    self.open_machine(hit.block);
                    return;
                }
                if let Some(tier) = cable_tier(hit.id) {
                    let def = cable_def(tier);
                    println!(
                        "Cabo {}: {}V, ate {}A, perde {}V/bloco",
                        def.tier.name(),
                        def.tier.volts(),
                        def.max_amps,
                        def.loss_volts_per_block
                    );
                    return;
                }
            }
            // Java: o uso secundário só desvia o clique do bloco
            // quando existe item em alguma mão. A peça implícita
            // da paleta criativa também conta como mão ocupada aqui;
            // ela é usada pela rotina de colocação logo abaixo.
            let use_block = !sneaking || (self.survival.mode != GameMode::Creative
                && self.held_stack().is_none() && self.survival.offhand().is_none());
            if initial_click && use_block {
                if hit.id == CRAFTING_TABLE {
                    self.open_ui(3, 3);
                    return;
                }
                if FurnaceKind::from_block(hit.id).is_some() {
                    self.open_furnace(hit.block);
                    return;
                }
                if crate::block::is_ender_chest(hit.id) {
                    self.open_ender_chest(hit.block);
                    return;
                }
                if crate::block::is_chest(hit.id) {
                    self.open_chest(hit.block);
                    return;
                }
                if hit.id == crate::block::BEACON {
                    self.use_beacon(hit.block);
                    return;
                }
                if hit.id == ENCHANTING_TABLE {
                    self.open_enchant(hit.block);
                    return;
                }
                if is_anvil(hit.id) {
                    self.open_anvil(hit.block);
                    return;
                }
                if hit.id == crate::block::BREWING_STAND {
                    self.open_brewing(hit.block);
                    return;
                }
                if is_bed(hit.id) {
                    self.try_sleep_in_bed(hit.block);
                    return;
                }
                if door_info(hit.id).is_some() {
                    if toggle_door(&mut self.world, hit.block).is_some() {
                        self.play_at_block(Sound::Door, hit.block);
                        self.queue_affected(hit.block);
                        if let Some(other) = door_other_half(&self.world, hit.block) {
                            self.queue_affected(other);
                        }
                    }
                    return;
                }
                // Portão de cerca e alçapão abrem/fecham no clique
                // direito, igual à porta (agachado coloca encostado).
                if crate::block::gate_info(hit.id).is_some() {
                    if toggle_gate(&mut self.world, hit.block).is_some() {
                        self.play_at_block(Sound::Door, hit.block);
                        self.queue_affected(hit.block);
                    }
                    return;
                }
                if crate::block::trapdoor_info(hit.id).is_some() {
                    if toggle_trapdoor(&mut self.world, hit.block).is_some() {
                        self.play_at_block(Sound::Door, hit.block);
                        self.queue_affected(hit.block);
                    }
                    return;
                }
                if crate::block::comparator_state(hit.id).is_some() {
                    let active=|p|self.streamer.is_active(p);
                    let scoped=self.shulker_session.as_ref().map(|s|crate::redstone::BoxComparator {
                        boxes:&s.boxes,kinetic:Some(&self.tech.kinetic),active:&active,
                    });
                    let cycled=if scoped.is_some() {
                        self.redstone.cycle_comparator_with_boxes(&mut self.world,hit.block,&self.furnaces,&self.chests,&self.items,scoped)
                    } else {
                        self.redstone.cycle_comparator(&mut self.world,hit.block,&self.furnaces,&self.chests,&self.items)
                    };
                    if cycled {
                        self.queue_affected(hit.block);
                    }
                    return;
                }
                if crate::block::repeater_state(hit.id).is_some() {
                    if self.redstone.cycle_repeater(&mut self.world, hit.block) {
                        self.queue_affected(hit.block);
                    }
                    return;
                }
                if hit.id == LEVER_OFF || hit.id == LEVER_ON {
                    let mut redstone = std::mem::replace(&mut self.redstone, Redstone::new());
                    redstone.toggle_lever(&mut self.world, hit.block);
                    self.redstone = redstone;
                    self.queue_affected(hit.block);
                    return;
                }
                if hit.id == BUTTON_OFF || hit.id == BUTTON_ON {
                    let mut redstone = std::mem::replace(&mut self.redstone, Redstone::new());
                    let changed = redstone.press_button(&mut self.world, hit.block);
                    self.redstone = redstone;
                    if changed { self.queue_affected(hit.block); }
                    return;
                }
            }
            if initial_click && hit.id==crate::block::PUMPKIN
                && self.held_stack().is_some_and(|stack|stack.item==crate::item::ITEM_SHEARS) {
                if let Some(seeds)=crate::pumpkin::carve(&mut self.world,hit.block,hit.normal,dir,&mut self.survival,&self.items){
                    let (dx,dz)=crate::block::facing_offset(crate::pumpkin::face(self.world.get_block(hit.block)).unwrap().1);
                    let point=Vec3::new(hit.block.x as f32+0.5+dx as f32*0.68,
                        hit.block.y as f32+0.7,hit.block.z as f32+0.5+dz as f32*0.68);
                    self.drops.push(DroppedItem::new(seeds,point,Vec3::new(dx as f32*1.5,1.0,dz as f32*1.5)));
                    self.queue_affected(hit.block);
                    self.play_at_block(Sound::BlockHit(crate::audio::Material::Leaves),hit.block);
                }
                return;
            }
            if initial_click
                && crate::farming::use_ground_tool(&mut self.world, hit, &mut self.survival, &self.items)
            {
                self.queue_affected(hit.block);
                return;
            }
            // Sementes, cenoura, batata e melancia plantam na terra arada;
            // verruga infernal planta na areia de almas.
            let held_item = self.held_stack().map(|stack| stack.item);
            let planting = match held_item {
                Some(ITEM_SEEDS) | Some(ITEM_CARROT) | Some(ITEM_MELON_SEEDS)
                | Some(crate::item::ITEM_POTATO)
                | Some(crate::item::ITEM_BEETROOT_SEEDS) | Some(crate::item::ITEM_PUMPKIN_SEEDS) => {
                    hit.id == FARMLAND
                }
                Some(ITEM_NETHER_WART) => hit.id == crate::block::SOUL_SAND,
                _ => false,
            };
            if initial_click && held_item == Some(crate::item::ITEM_LADDER) {
                if let Some(pos) = crate::building::place_ladder(&mut self.world,hit.block,hit.normal) {
                    self.queue_affected(pos);
                    self.fluids.notify(pos);
                    self.play_at_block(Sound::BlockPlace(crate::audio::Material::Wood),pos);
                    if self.survival.mode == GameMode::Survival {
                        self.survival.inventory.consume_from(self.survival.inventory.selected,1);
                    }
                }
                return;
            }
            if planting {
                let pos = IVec3::new(hit.block.x, hit.block.y + 1, hit.block.z);
                let planted = if held_item == Some(ITEM_SEEDS) {
                    plant_seeds(&mut self.world, pos)
                } else {
                    plant_crop(&mut self.world, pos, held_item.expect("conferido acima"))
                };
                if planted {
                    self.queue_affected(pos);
                    if self.survival.mode == GameMode::Survival {
                        let slot = self.survival.inventory.selected;
                        self.survival.inventory.consume_from(slot, 1);
                    }
                }
                return;
            }
            // Isqueiro acende portal mirando a moldura de obsidiana.
            if initial_click && self.use_flint_and_steel(hit) {
                return;
            }
            // Garrafa vazia enche na água/calderão mirado.
            if initial_click && crate::block::cauldron_level(hit.id).is_some()
                && self.held_stack().is_some_and(|s| s.item == crate::item::ITEM_WATER_BOTTLE)
            {
                // Garrafa com água interage com qualquer caldeirão
                // mirado; se já estiver cheio, não bebe por engano.
                self.apply_bucket_action(crate::bucket::BucketAction::PourBottle(hit.block));
                return;
            }
            if initial_click && self.fill_bottle(Some(hit)) {
                return;
            }
            // Balde e armadura têm prioridade sobre colocar bloco.
            if initial_click && self.use_bucket(Some(hit)) {
                return;
            }
            if initial_click && self.survival.equip_held_armor(&self.items) {
                println!("Armadura vestida ({} pontos).", self.survival.armor_points(&self.items));
                return;
            }
            if let Some(held_frame)=self.held_stack().filter(|s|matches!(s.item,crate::item::ITEM_ITEM_FRAME|crate::item::ITEM_GLOW_ITEM_FRAME)){
                if initial_click{
                    let reach=if self.survival.mode.is_creative(){5.0}else{4.5};
                    if let Some(target)=crate::raycast::raycast_selection(&self.world,eye,dir,reach){
                        if let Some(frame)=crate::item_frame::ItemFrame::placed_variant(target.place_pos(),target.normal,held_frame.item==crate::item::ITEM_GLOW_ITEM_FRAME){
                            if self.world.place_item_frame(frame){
                                if self.survival.mode==GameMode::Survival{
                                    self.survival.inventory.consume_from(self.survival.inventory.selected,1);
                                }
                                self.notify_frame(frame);
                            }
                        }
                    }
                }
                return;
            }
            // Bloco canônico a colocar (item da mão ou paleta do criativo).
            let block_to_place = if self.survival.mode.is_creative()
                && self.held_stack().is_none()
            {
                Some(CREATIVE_PALETTES[self.palette_page][self.survival.inventory.selected])
            } else {
                self.held_stack()
                    .and_then(|stack| self.items.get(stack.item))
                    .and_then(|def| def.places)
            };
            if let Some(block) = block_to_place {
                let facing = facing_from_look(dir);
                let hit_point = eye + dir * hit.distance;
                let hit_frac_y = hit_point.y - hit_point.y.floor();
                let pos = hit.place_pos();
                let consume = |app: &mut Self| {
                    if app.survival.mode == GameMode::Survival {
                        let slot = app.survival.inventory.selected;
                        app.survival.inventory.consume_from(slot, 1);
                    }
                };
                // Laje fundindo na laje mirado vira dupla.
                if block == WOOD_SLAB_BOTTOM || block == STONE_SLAB_BOTTOM {
                    let stone = block == STONE_SLAB_BOTTOM;
                    if try_merge_slab(&mut self.world, hit.block, stone, hit.normal.y, hit_frac_y)
                    {
                        self.queue_affected(hit.block);
                        self.redstone.notify(hit.block);
                        self.play_at_block(
                            Sound::BlockPlace(material_for_block(block)),
                            hit.block,
                        );
                        consume(self);
                        return;
                    }
                }
                if block == crate::block::PURPUR_SLAB {
                    let completes = match self.world.get_block(hit.block) {
                        crate::block::PURPUR_SLAB => hit.normal.y > 0 || (hit.normal.y == 0 && hit_frac_y >= 0.5),
                        crate::block::PURPUR_SLAB_TOP => hit.normal.y < 0 || (hit.normal.y == 0 && hit_frac_y < 0.5),
                        _ => false,
                    };
                    if completes && !self.player.aabb().intersects(Aabb::block(hit.block)) {
                        self.world.set_block(hit.block, crate::block::PURPUR_SLAB_DOUBLE);
                        self.queue_affected(hit.block);
                        self.redstone.notify(hit.block);
                        self.play_at_block(Sound::BlockPlace(material_for_block(block)), hit.block);
                        consume(self);
                        return;
                    }
                }
                // Não colocar bloco sólido dentro do próprio jogador.
                let solid_at = |app: &Self, at: IVec3, id: BlockId| -> bool {
                    app.world.registry.get(id).solid
                        && shape_boxes(id).iter().any(|(min, max)| {
                            app.player.aabb().intersects(Aabb {
                                min: Vec3::new(
                                    at.x as f32 + min[0],
                                    at.y as f32 + min[1],
                                    at.z as f32 + min[2],
                                ),
                                max: Vec3::new(
                                    at.x as f32 + max[0],
                                    at.y as f32 + max[1],
                                    at.z as f32 + max[2],
                                ),
                            })
                        })
                };
                // Cama e porta ocupam 2 células.
                if block == BED_FOOT {
                    let (dx, dz) = crate::block::facing_offset(facing);
                    let head = IVec3::new(pos.x + dx, pos.y, pos.z + dz);
                    if solid_at(self, pos, block) || solid_at(self, head, block) {
                        return;
                    }
                    if place_bed(&mut self.world, pos, facing) {
                        self.queue_affected(pos);
                        self.queue_affected(head);
                        self.redstone.notify(pos);
                        consume(self);
                    }
                    return;
                }
                if block == DOOR_LOWER_CLOSED {
                    let upper = IVec3::new(pos.x, pos.y + 1, pos.z);
                    if solid_at(self, pos, block) || solid_at(self, upper, block) {
                        return;
                    }
                    if place_door(&mut self.world, pos, facing) {
                        self.queue_affected(pos);
                        self.queue_affected(upper);
                        self.redstone.notify(pos);
                        consume(self);
                    }
                    return;
                }
                // Variante final por tipo: laje pela face/altura, escada
                // pela direção do olhar, resto é o próprio bloco.
                // Cinética: eixo/engrenagem/caixa pegam o eixo da face
                // clicada; roda d'água fica horizontal; correia anda
                // para onde o jogador olha.
                let kinetic_placed = KineticKind::from_block(block).map(|kind| {
                    let axis = if hit.normal.x != 0 {
                        0
                    } else if hit.normal.y != 0 {
                        1
                    } else {
                        2
                    };
                    match kind {
                        KineticKind::Shaft => shaft_block(axis),
                        KineticKind::Gear => gear_block(axis),
                        KineticKind::LargeGear => large_gear_block(axis),
                        KineticKind::Gearbox => gearbox_block(axis),
                        KineticKind::Waterwheel => waterwheel_block(if axis == 1 {
                            if facing % 2 == 0 { 0 } else { 2 }
                        } else {
                            axis
                        }),
                        KineticKind::Belt => belt_block(facing),
                        _ => block,
                    }
                });
                let mut placed = if let Some(placed) = kinetic_placed {
                    placed
                } else if block == WOOD_SLAB_BOTTOM {
                    crate::block::slab_block(false, slab_placement(hit.normal.y, hit_frac_y))
                } else if block == STONE_SLAB_BOTTOM {
                    crate::block::slab_block(true, slab_placement(hit.normal.y, hit_frac_y))
                } else if block == WOOD_STAIRS {
                    stairs_placement(false, facing)
                } else if block == STONE_STAIRS {
                    stairs_placement(true, facing)
                } else if block == crate::block::PURPUR_SLAB {
                    if slab_placement(hit.normal.y, hit_frac_y) == 1 {
                        crate::block::PURPUR_SLAB_TOP
                    } else {
                        crate::block::PURPUR_SLAB
                    }
                } else if block == crate::block::PURPUR_STAIRS {
                    crate::end_city::purpur_stairs(facing, slab_placement(hit.normal.y, hit_frac_y) == 1,
                        crate::end_city::StairShape::Straight).unwrap_or(block)
                } else if block == crate::block::PURPUR_PILLAR_Y {
                    if hit.normal.x != 0 { crate::block::PURPUR_PILLAR_X }
                    else if hit.normal.z != 0 { crate::block::PURPUR_PILLAR_Z }
                    else { crate::block::PURPUR_PILLAR_Y }
                } else if block.0 == crate::block::END_ROD.0 + 4 {
                    let normal = hit.normal;
                    let direction = if normal.z < 0 { 0 } else if normal.z > 0 { 1 }
                        else if normal.x > 0 { 2 } else if normal.x < 0 { 3 }
                        else if normal.y > 0 { 4 } else { 5 };
                    BlockId(crate::block::END_ROD.0 + direction)
                } else if block == crate::block::FENCE_GATE_CLOSED {
                    crate::block::gate_block(false, facing)
                } else if block == crate::block::TRAPDOOR_BOTTOM_CLOSED {
                    trapdoor_placement(hit.normal, hit_frac_y, facing)
                } else if crate::block::comparator_state(block).is_some() {
                    crate::block::comparator_block(facing,false,0)
                } else if crate::block::repeater_state(block).is_some() {
                    crate::block::repeater_block(facing, 1, false)
                } else if let Some((lit,_))=crate::pumpkin::face(block) {
                    crate::pumpkin::block_for_face(lit,crate::pumpkin::placement_face(dir))
                } else if let Some(h)=crate::bee::HivePose::from_id(block){
                    if self.world.bees.hives.len()>=crate::bee::MAX_HIVES{return;}
                    crate::bee::HivePose{facing:facing^1,full:false,..h}.id()
                } else if block == crate::block::DRAGON_HEAD {
                    let n=hit.normal;
                    if n.y < 0 { return; }
                    let face=if n.y == 0 {
                        if n.z < 0 {0} else if n.z > 0 {1} else if n.x > 0 {2} else {3}
                    } else { facing ^ 1 };
                    let id=crate::block::dragon_head_block(n.y==0,face);
                    if !crate::block::dragon_head_support(pos,id).is_some_and(|p|self.world.is_solid(p)) { return; }
                    id
                } else if block == crate::block::LANTERN {
                    lantern_placement(hit.normal.y)
                } else {
                    block
                };
                if solid_at(self, pos, placed) {
                    return;
                }
                let current = self.world.get_block(pos);
                if current.is_air() || is_fluid(current) {
                    if placed == crate::block::CHORUS_FLOWER
                        && (!current.is_air() || !crate::farming::chorus_flower_supported(&self.world,pos))
                    {
                        return;
                    }
                    // Tocha, fio, alavanca e botão precisam de apoio embaixo.
                    if needs_floor_support(placed) || placed == TORCH {
                        let below = IVec3::new(pos.x, pos.y - 1, pos.z);
                        let supported = if crate::block::repeater_state(placed).is_some() || crate::block::comparator_state(placed).is_some() {
                            crate::building::repeater_floor_supported(&self.world, below)
                        } else {
                            self.world.is_solid(below)
                        };
                        if !supported {
                            return;
                        }
                    }
                    if placed == SAPLING {
                        let below = IVec3::new(pos.x, pos.y - 1, pos.z);
                        let support = self.world.get_block(below);
                        if support != GRASS && support != DIRT && support != FARMLAND {
                            return;
                        }
                    }
                    // Lanterna pendurada pede sólido em cima; em pé
                    // e trilho já passam pelo apoio embaixo acima.
                    if placed == crate::block::LANTERN_HANGING {
                        let above = IVec3::new(pos.x, pos.y + 1, pos.z);
                        if !self.world.is_solid(above) {
                            return;
                        }
                    }
                    if placed == SUGAR_CANE && !can_plant_cane(&self.world, pos) {
                        println!("Cana precisa de areia/terra/grama com água ao lado.");
                        return;
                    }
                    if crate::block::is_small_mushroom(placed)
                        && !crate::farming::can_plant_small_mushroom(&self.world, pos)
                    {
                        println!("Cogumelo precisa de um apoio firme em local escuro.");
                        return;
                    }
                    // Planta/cacto/camada de neve precisam de apoio sólido.
                    if crate::block::is_plant(placed)
                        || placed == crate::block::CACTUS
                        || placed == crate::block::SNOW_LAYER
                    {
                        let below = IVec3::new(pos.x, pos.y - 1, pos.z);
                        if !self.world.is_solid(below) {
                            return;
                        }
                    }
                    let held_item = self.held_stack().map(|stack| stack.item);
                    if placed == crate::block::CAKE {
                        if !crate::cake::place(&mut self.world, pos) { return; }
                    } else if placed == crate::block::ENDER_CHEST {
                        placed = crate::storage::ender_chest_block(ChestFacing::from_look(dir));
                        self.world.set_block(pos, placed);
                    } else if placed == CHEST {
                        let mode = if !sneaking { ChestJoinMode::Auto }
                            else if crate::block::is_chest(hit.id) { ChestJoinMode::Against(hit.block) }
                            else { ChestJoinMode::Isolated };
                        let Some((id,other)) = crate::storage::place_chest(
                            &mut self.world, pos, ChestFacing::from_look(dir), mode) else { return; };
                        placed = id;
                        self.redstone.notify_chest_inventory(&self.world, pos);
                        if let Some(other) = other { self.queue_affected(other); }
                    } else {
                        self.world.set_block(pos, placed);
                    }
                    if matches!(placed,crate::block::SAND|crate::block::GRAVEL) {
                        self.notify_falling(pos);
                    }
                    self.play_at_block(
                        Sound::BlockPlace(material_for_block(placed)),
                        pos,
                    );
                    self.particles.burst_place(
                        pos,
                        self.world.registry.get(placed).face_tile(0),
                    );
                    if !self.viewmodel.is_swinging() {
                        self.viewmodel.trigger_swing();
                    }
                    if is_machine(placed) {
                        let tier = held_item
                            .map(placed_tier_for_item)
                            .unwrap_or(crate::tech::VoltageTier::Low);
                        if let Some(kind) = MachineKind::from_block(placed) {
                            self.tech.ensure_machine(pos, kind, tier);
                        }
                    }
                    if conduit_tier(placed).is_some() {
                        self.tech.ensure_conduit(pos);
                    }
                    if is_digital_device(placed) {
                        self.tech.ensure_digital_device(pos, placed);
                    }
                    if is_kinetic_block(placed) {
                        self.tech.ensure_kinetic(pos);
                    }
                    for cell in extinguish_broken_portals(&mut self.world, pos) {
                        self.queue_affected(cell);
                    }
                    if crate::block::detector_rail_state(placed).is_some() {
                        self.carts.refresh_detector_cell(&self.world, pos);
                    }
                    if crate::campfire::is_campfire(placed) {
                        self.campfire_view.refresh(&self.world,pos);
                    }
                    self.queue_affected(pos);
                    self.redstone.notify(pos);
                    self.fluids.notify(pos);
                    self.check_chorus_neighbors(pos);
                    consume(self);
                    if placed == crate::block::BEACON {
                        self.beacons.entry(pos).or_default();
                        println!("Farol colocado: monte a piramide mineral embaixo, pague com barra/diamante/esmeralda clicando nele.");
                    }
                    if placed == crate::block::WITHER_SKULL {
                        self.try_summon_wither(pos);
                    }
                    return;
                }
            }
        }
        // Interações com blocos e entidades têm prioridade. Na ausência
        // delas, clique inicia a puxada; repetição nunca dispara.
        if self.held_stack().is_some_and(|s| s.item == crate::item::ITEM_BOW)
            && (!initial_click || self.bow_draw.begin(&self.survival.inventory, self.survival.mode))
        {
            return;
        }
        if self.held_stack().is_some_and(|s| s.item == crate::item::ITEM_SHIELD) {
            if initial_click {
                self.shield.begin_in_hand(&self.survival, crate::shield::ShieldHand::Main);
            }
            return;
        }
        // Mirando o ar/superfície de fluido: garrafa, balde e armadura.
        if self.held_stack().is_some_and(|st| st.item == crate::item::ITEM_FISHING_ROD) {
            if initial_click { self.use_fishing_rod(eye, dir); }
            return;
        }
        if initial_click && self.fill_bottle(None) {
            return;
        }
        if initial_click && self.use_bucket(None) {
            return;
        }
        if initial_click && self.survival.equip_held_armor(&self.items) {
            println!("Armadura vestida ({} pontos).", self.survival.armor_points(&self.items));
            return;
        }
        // Poção arremessável joga; poção de beber começa o gole
        // (1,6 s segurando o botão direito, barra no HUD).
        if initial_click && self.held_stack().is_some_and(|s| s.item == crate::item::ITEM_MILK_BUCKET) {
            if self.drink.is_none() {
                self.drink = Some((self.survival.inventory.selected, crate::item::ITEM_MILK_BUCKET, DRINK_SECS));
            }
            return;
        }
        if initial_click && self.use_potion() {
            return;
        }
        if initial_click && self.drink.is_none()
            && !self.eating.begin(&self.survival, &self.items)
        {
            // A secundária só recebe a ação que a principal não usou.
            self.shield.begin_in_hand(&self.survival, crate::shield::ShieldHand::Off);
        }
    }

    fn try_shield_block(&mut self, incoming: Vec3, damage: f32) -> bool {
        if self.survival.is_dead() { return false; }
        let look = self.player.look_dir();
        match self.shield.block_hit_in_hands(&mut self.survival, look, incoming, damage) {
            crate::shield::ShieldBlock::Miss => false,
            crate::shield::ShieldBlock::Blocked { broke } => {
                self.audio.play(if broke { Sound::ShieldBreak } else { Sound::ShieldBlock }, 0.65);
                true
            }
        }
    }

    fn tick_eating(&mut self, dt: f32) {
        let held = (self.mouse_right || self.keys.contains(&KeyCode::KeyR))
            && self.grabbed && !self.ui_open && self.drink.is_none();
        let before = self.eating.progress();
        let original=self.advancement_session.is_some().then(||self.held_stack()).flatten();
        let completion = self.eating.advance(dt, held, &mut self.survival, &self.items);
        if let Some(completion) = completion {
            self.audio.play(Sound::Eat, 0.8);
            if let Some(stack)=original.as_ref().filter(|s|s.item==completion.item){
                self.observe_qa_advancement(crate::advancement::Event::Consumed(stack));
            }
            if completion.item == ITEM_CHORUS_FRUIT {
                self.chorus_counter += 1;
                let seed = self.base_seed ^ self.chorus_counter.wrapping_mul(0xC040_5001);
                if let Some(dest) = chorus_teleport_target(&self.world, self.player.pos, seed) {
                    self.swim_audio.reset();
                    self.player.pos = dest;
                    self.player.vel = Vec3::ZERO;
                    self.fall_peak_y = dest.y;
                }
            } else if completion.consumed && self.held_stack().is_some_and(|s| s.item == completion.item) {
                // Manter o botão repete só o mesmo alimento que ainda
                // estiver na mão; a tigela devolvida não vira comida.
                self.eating.begin(&self.survival, &self.items);
            }
        } else {
            let after = self.eating.progress();
            if (before < 0.35 && after >= 0.35) || (before < 0.67 && after >= 0.67) {
                self.audio.play(Sound::Eat, 0.45);
            }
        }
    }

    /// Dormir na cama mirado: só à noite, sem monstro perto; define o
    /// spawn e pula para a manhã.
    fn try_sleep_in_bed(&mut self, bed_pos: IVec3) {
        if self.world.dimension != Dimension::Overworld {
            // Contido: sem explosão de cama nesta fase, só recusa.
            println!("Nao da para dormir fora do mundo principal.");
            return;
        }
        let hostile_near = self.mobs.iter().any(|m| {
            m.def().hostile && (m.pos - self.player.pos).length() <= SLEEP_MONSTER_RADIUS
        });
        let Some((outcome, registered)) = use_bed_for_sleep(
            &self.world, bed_pos, &mut self.day, hostile_near
        ) else { return; };
        if let Some(spawn) = registered {
            self.spawn = spawn;
        }
        match outcome {
            SleepResult::Slept => {
                self.survival.phantom_rest.slept();
                self.observe_qa_advancement(crate::advancement::Event::Slept);
                // Dormir limpa o tempo, como no clássico.
                if self.weather.kind.is_precipitating() {
                    self.weather = Weather::from_save(
                        WeatherKind::Clear,
                        300.0,
                        self.weather.rng_state(),
                    );
                }
                println!("Você dormiu. Bom dia! Spawn definido na cama.");
            }
            SleepResult::Daytime if registered.is_some() => {
                println!("Ponto de renascimento definido na cama. Só dá para dormir à noite.");
            }
            SleepResult::Daytime => println!("Só dá para dormir à noite."),
            SleepResult::MonstersNearby => {
                println!("Não dá para dormir: há monstros por perto.")
            }
        }
    }

    // Só a sala QA assinada habilita avanços por enquanto. O atalho
    // padrão L abre a tela e Esc/L fecham, sem interferir em outras UIs.
    fn open_advancement_screen(&mut self)->bool{
        if self.screen!=ShellScreen::Playing||self.ui_open||self.survival.is_dead(){return false;}
        let Some(session)=&self.advancement_session else{return false;};
        let data=crate::vanilla_data::global();
        #[cfg(test)]
        let data=self.advancement_recipe_fixture.as_ref().or(data);
        let catalog=data.map(|d|&d.advancements);
        #[cfg(test)]
        let catalog=self.advancement_fixture.as_ref().or(catalog);
        let Some(catalog)=catalog else{return false;};
        let view=crate::hud::advancement_screen::Screen::new(catalog,&session.progress,data,crate::texpack::global(),&self.items);
        self.open_ui(2,2);
        self.advancement_screen=Some(view);
        true
    }
    fn advancement_screen_key(&mut self,code:KeyCode,state:ElementState,repeat:bool)->bool{
        if self.advancement_screen.is_some(){
            if state==ElementState::Pressed&&!repeat&&matches!(code,KeyCode::Escape|KeyCode::KeyL){self.close_ui();}
            if state==ElementState::Released{self.keys.remove(&code);}
            return true;
        }
        state==ElementState::Pressed&&!repeat&&code==KeyCode::KeyL&&self.open_advancement_screen()
    }

    fn open_ui(&mut self, craft_width: usize, craft_height: usize) {
        self.close_ui();
        self.craft_grid = CraftingGrid::new(craft_width, craft_height);
        self.furnace_open = None;
        self.chest_open = None;
        self.enchant_open = None;
        self.anvil_open = None;
        self.brewing_open = None;
        self.machine_open = None;
        self.terminal_open = None;
        self.cpu_open = None;
        self.trade_open = None;
        self.creative_search_focused = false;
        self.creative_personal = false;
        if self.creative_tab == crate::hud::CreativeTab::Personal {
            self.switch_creative_tab(crate::hud::CreativeTab::Building, false);
        }
        self.ui_open = true;
        self.mouse_left = false;
        self.mouse_right = false;
        self.breaking.reset();
        self.set_grab(false);
    }

    fn open_furnace(&mut self, pos: IVec3) {
        if self.shulker_session.is_some() { return; }
        self.play_at_block(Sound::UiClick, pos);
        self.close_ui();
        self.furnaces.entry(pos).or_insert_with(FurnaceState::new);
        self.redstone.notify_furnace_inventory(&self.world,pos);
        self.furnace_open = Some(pos);
        self.chest_open = None;
        self.enchant_open = None;
        self.anvil_open = None;
        self.brewing_open = None;
        self.machine_open = None;
        self.terminal_open = None;
        self.cpu_open = None;
        self.ui_open = true;
        self.mouse_left = false;
        self.mouse_right = false;
        self.breaking.reset();
        self.set_grab(false);
    }

    fn open_chest(&mut self, pos: IVec3) {
        self.open_chest_with_loot(pos, |seed,items| {
            crate::vanilla_data::global()?.chest_loot_roll(
                crate::vanilla_loot::ChestLootKind::OuterIsland,seed,items
            )
        });
    }

    fn open_chest_with_loot(&mut self, pos:IVec3, mut roll:impl FnMut(u64,&ItemRegistry)->Option<Vec<ItemStack>>) {
        let Some(view)=world_chest_view(&self.world,pos) else {return;};
        if !self.world.ship_treasures().is_empty() {
            let (first,second)=view.halves();
            for half in std::iter::once(first).chain(second) {
                use crate::ship_treasure::{open_ship_treasure,Outcome};
                if let Outcome::Filled(_) = open_ship_treasure(
                    &mut self.world,&mut self.chests,half,&self.items,
                    |seed|roll(seed,&self.items)
                ) {
                    self.redstone.notify_chest_inventory(&self.world,half);
                }
            }
        }
        self.play_at_block(Sound::Chest, pos);
        self.close_ui();
        self.chests.entry(pos).or_insert_with(ChestState::new);
        self.redstone.notify_chest_inventory(&self.world, pos);
        self.chest_open = Some(pos);
        self.furnace_open = None;
        self.enchant_open = None;
        self.anvil_open = None;
        self.brewing_open = None;
        self.machine_open = None;
        self.terminal_open = None;
        self.cpu_open = None;
        self.ui_open = true;
        self.mouse_left = false;
        self.mouse_right = false;
        self.breaking.reset();
        self.set_grab(false);
    }

    fn open_enchant(&mut self, pos: IVec3) {
        if self.shulker_session.is_some() { return; }
        self.close_ui();
        self.enchanting.entry(pos).or_default();
        self.enchant_open = Some(pos);
        self.furnace_open = None;
        self.chest_open = None;
        self.anvil_open = None;
        self.brewing_open = None;
        self.ui_open = true;
        self.mouse_left = false;
        self.mouse_right = false;
        self.breaking.reset();
        self.set_grab(false);
    }

    fn open_anvil(&mut self, pos: IVec3) {
        if self.shulker_session.is_some() { return; }
        self.close_ui();
        self.anvils.entry(pos).or_default();
        self.anvil_open = Some(pos);
        self.furnace_open = None;
        self.chest_open = None;
        self.enchant_open = None;
        self.brewing_open = None;
        self.ui_open = true;
        self.mouse_left = false;
        self.mouse_right = false;
        self.breaking.reset();
        self.set_grab(false);
    }

    fn open_brewing(&mut self, pos: IVec3) {
        if self.shulker_session.is_some() { return; }
        self.play_at_block(Sound::UiClick, pos);
        self.close_ui();
        self.brewing.entry(pos).or_default();
        self.brewing_open = Some(pos);
        self.furnace_open = None;
        self.chest_open = None;
        self.enchant_open = None;
        self.anvil_open = None;
        self.machine_open = None;
        self.terminal_open = None;
        self.cpu_open = None;
        self.trade_open = None;
        self.ui_open = true;
        self.mouse_left = false;
        self.mouse_right = false;
        self.breaking.reset();
        self.set_grab(false);
    }

    fn open_machine(&mut self, pos: IVec3) {
        if self.shulker_session.is_some() { return; }
        self.close_ui();
        self.machine_open = Some(pos);
        self.terminal_open = None;
        self.cpu_open = None;
        self.furnace_open = None;
        self.chest_open = None;
        self.enchant_open = None;
        self.anvil_open = None;
        self.brewing_open = None;
        self.ui_open = true;
        self.mouse_left = false;
        self.mouse_right = false;
        self.breaking.reset();
        self.set_grab(false);
    }

    fn open_terminal(&mut self, pos: IVec3) {
        if self.shulker_session.is_some() { return; }
        self.close_ui();
        self.tech.ensure_digital_device(pos, STORAGE_TERMINAL);
        self.terminal_open = Some(pos);
        self.terminal_search.clear();
        self.terminal_scroll = TerminalScroll::new();
        self.furnace_open = None;
        self.chest_open = None;
        self.enchant_open = None;
        self.anvil_open = None;
        self.brewing_open = None;
        self.machine_open = None;
        self.cpu_open = None;
        self.ui_open = true;
        self.mouse_left = false;
        self.mouse_right = false;
        self.breaking.reset();
        self.set_grab(false);
    }

    fn open_cpu(&mut self, pos: IVec3) {
        if self.shulker_session.is_some() { return; }
        self.close_ui();
        self.tech.ensure_digital_device(pos, CRAFTING_CPU);
        self.cpu_open = Some(pos);
        self.furnace_open = None;
        self.chest_open = None;
        self.enchant_open = None;
        self.anvil_open = None;
        self.brewing_open = None;
        self.machine_open = None;
        self.terminal_open = None;
        self.ui_open = true;
        self.mouse_left = false;
        self.mouse_right = false;
        self.breaking.reset();
        self.set_grab(false);
    }

    /// Resumo da rede deste dispositivo para terminal/F3/terminal do SO.
    fn digital_status_text(&self, pos: IVec3) -> String {
        match self.tech.digital.status_for(&self.world, &self.tech.machines, pos) {
            Some(status) => status.summary(),
            None => "SEM CONTROLADOR - LIGUE COM CONDUITE".to_string(),
        }
    }

    /// Total da lista filtrada do terminal aberto (para prender a
    /// rolagem sem desenhar nada).
    fn terminal_total(&self, pos: IVec3) -> usize {
        self.tech
            .digital
            .entries(&self.world, &self.tech.machines, pos, &self.terminal_search, &self.items)
            .len()
    }

    /// Clique no terminal: linha retira (direito = 1, shift = craftar),
    /// clique com pilha no cursor deposita, shift no inventário deposita.
    fn terminal_click(&mut self, pos: IVec3, right: bool) {
        let layout = terminal_layout(self.aspect());
        let Some(hit) = terminal_hit_test(&layout, self.mouse_ndc) else {
            return;
        };
        let shift = ui_shift_pressed(self.mod_keys());
        match hit {
            TerminalHit::Inventory(i) => {
                if shift {
                    if let Some(stack) = self.survival.inventory.slots[i].take() {
                        let leftover = self.tech.digital.deposit(
                            &self.world,
                            &self.tech.machines,
                            pos,
                            stack,
                        );
                        if let Some(leftover) = leftover {
                            if leftover.count == stack.count {
                                println!(
                                    "Nao depositou: {}",
                                    if is_storable(&stack) {
                                        "rede sem energia ou celulas cheias"
                                    } else {
                                        "item com durabilidade/encantamento/nome nao entra na rede"
                                    }
                                );
                            }
                            self.survival.inventory.slots[i] = Some(leftover);
                        }
                    }
                } else {
                    let cursor = self.cursor_stack.take();
                    self.cursor_stack =
                        self.survival.inventory.click_slot(i, cursor, right, &self.items);
                }
            }
            TerminalHit::List => {
                if let Some(stack) = self.cursor_stack.take() {
                    self.cursor_stack = self.tech.digital.deposit(
                        &self.world,
                        &self.tech.machines,
                        pos,
                        stack,
                    );
                }
            }
            TerminalHit::Row(row) => {
                if let Some(stack) = self.cursor_stack.take() {
                    self.cursor_stack = self.tech.digital.deposit(
                        &self.world,
                        &self.tech.machines,
                        pos,
                        stack,
                    );
                    return;
                }
                let entries = self.tech.digital.entries(
                    &self.world,
                    &self.tech.machines,
                    pos,
                    &self.terminal_search,
                    &self.items,
                );
                self.terminal_scroll.clamp(entries.len());
                let Some(index) = self.terminal_scroll.entry_index(row, entries.len()) else {
                    return;
                };
                let entry = entries[index];
                if shift {
                    match self.tech.digital.request_craft(
                        &self.world,
                        &self.tech.machines,
                        pos,
                        entry.item,
                        1,
                    ) {
                        Ok(missing) if missing.is_empty() => {
                            println!("Autocrafting pedido: 1 lote.");
                        }
                        Ok(missing) => {
                            let names: Vec<String> = missing
                                .iter()
                                .map(|(item, n)| {
                                    format!(
                                        "{} x{}",
                                        self.items.get(*item).map(|d| nome_exibido(d.name)).unwrap_or("item"),
                                        n
                                    )
                                })
                                .collect();
                            println!("Autocrafting esperando: falta {}", names.join(", "));
                        }
                        Err(e) => println!("Autocrafting: {}", e.message()),
                    }
                    return;
                }
                let max = if right { 1 } else { 64 };
                if let Some(stack) = self.tech.digital.withdraw(
                    &self.world,
                    &self.tech.machines,
                    pos,
                    entry.item,
                    max,
                    &self.items,
                ) {
                    self.cursor_stack = Some(stack);
                } else {
                    println!("Nada para retirar (estoque zero ou rede sem energia).");
                }
            }
        }
    }

    /// Clique na CPU: grade monta o padrão, GRAVAR registra, clique no
    /// padrão pede lote (shift = 8), PARAR cancela devolvendo tudo.
    fn cpu_click(&mut self, pos: IVec3, right: bool) {
        let layout = cpu_layout(self.aspect());
        let Some(hit) = cpu_hit_test(&layout, self.mouse_ndc) else {
            return;
        };
        let shift = ui_shift_pressed(self.mod_keys());
        match hit {
            CpuHit::Inventory(i) => {
                let cursor = self.cursor_stack.take();
                self.cursor_stack =
                    self.survival.inventory.click_slot(i, cursor, right, &self.items);
            }
            CpuHit::Grid(cell) => {
                let mut holder = Inventory::new();
                holder.slots[0] = self.cpu_grid[cell];
                let cursor = self.cursor_stack.take();
                self.cursor_stack = holder.click_slot(0, cursor, right, &self.items);
                self.cpu_grid[cell] = holder.slots[0];
            }
            CpuHit::Encode => {
                let cells: Vec<Option<ItemStack>> = self.cpu_grid.to_vec();
                match Pattern::from_grid(&cells, &self.recipes, &self.items) {
                    Some(pattern) => {
                        let name = self
                            .items
                            .get(pattern.output)
                            .map(|d| nome_exibido(d.name))
                            .unwrap_or("item")
                            .to_string();
                        self.tech.ensure_digital_device(pos, CRAFTING_CPU);
                        let ok = self
                            .tech
                            .digital
                            .cpus
                            .get_mut(&pos)
                            .map(|cpu| cpu.add_pattern(pattern))
                            .unwrap_or(false);
                        if ok {
                            println!("Padrao gravado: {name}. Clique nele para craftar.");
                        } else {
                            println!("CPU cheia de padroes (maximo 9).");
                        }
                    }
                    None => println!(
                        "Grade nao casa com receita (ou usa ferramenta/armadura)."
                    ),
                }
            }
            CpuHit::Pattern(index) => {
                let output = self
                    .tech
                    .digital
                    .cpus
                    .get(&pos)
                    .and_then(|cpu| cpu.patterns.get(index))
                    .map(|p| p.output);
                if let Some(output) = output {
                    let batches = if shift { 8 } else { 1 };
                    match self.tech.digital.request_craft(
                        &self.world,
                        &self.tech.machines,
                        pos,
                        output,
                        batches,
                    ) {
                        Ok(missing) if missing.is_empty() => {
                            println!("Autocrafting pedido: {batches} lote(s).");
                        }
                        Ok(missing) => {
                            let names: Vec<String> = missing
                                .iter()
                                .map(|(item, n)| {
                                    format!(
                                        "{} x{}",
                                        self.items.get(*item).map(|d| nome_exibido(d.name)).unwrap_or("item"),
                                        n
                                    )
                                })
                                .collect();
                            println!("Autocrafting esperando: falta {}", names.join(", "));
                        }
                        Err(e) => println!("Autocrafting: {}", e.message()),
                    }
                }
            }
            CpuHit::Cancel => {
                let leftovers = self.tech.digital.cancel_job(
                    &self.world,
                    &self.tech.machines,
                    pos,
                    &self.items,
                );
                for stack in leftovers {
                    if let Some(leftover) = self.survival.inventory.add(stack, &self.items) {
                        self.drop_stack(leftover, 0.0);
                    }
                }
                println!("Trabalho cancelado; ingredientes devolvidos.");
            }
        }
    }

    /// Clique na tela da máquina: mesmos gestos da fornalha. Entrada só
    /// aceita item com receita da máquina, combustível só no gerador,
    /// saída não aceita inserção (só retirar/mesclar igual).
    fn machine_click(&mut self, pos: IVec3, right: bool, shift: bool) {
        let layout = furnace_layout(self.aspect());
        let Some(hit) = furnace_hit_test(&layout, self.mouse_ndc) else {
            return;
        };
        let Some(mut machine) = self.tech.machines.get(&pos).copied() else {
            return;
        };
        match hit {
            FurnaceHit::Inventory(i) => {
                if shift {
                    if let Some(stack) = self.survival.inventory.slots[i] {
                        let target = if machine.kind == MachineKind::Generator
                            && crate::furnace::is_fuel(stack.item)
                        {
                            &mut machine.fuel
                        } else if machine_accepts_input(machine.kind, stack.item) {
                            &mut machine.input
                        } else {
                            return;
                        };
                        let moved = insert_into_slot(target, stack, &self.items);
                        self.survival.inventory.slots[i] = if moved >= stack.count {
                            None
                        } else {
                            Some(ItemStack { count: stack.count - moved, ..stack })
                        };
                    }
                } else {
                    let cursor = self.cursor_stack.take();
                    self.cursor_stack =
                        self.survival.inventory.click_slot(i, cursor, right, &self.items);
                }
            }
            FurnaceHit::Input => {
                let kind = machine.kind;
                self.loose_slot_click(&mut machine.input, right, |stack| {
                    machine_accepts_input(kind, stack.item)
                });
            }
            FurnaceHit::Fuel => {
                let is_generator = machine.kind == MachineKind::Generator;
                self.loose_slot_click(&mut machine.fuel, right, |stack| {
                    is_generator && crate::furnace::is_fuel(stack.item)
                });
            }
            FurnaceHit::Output => {
                if shift {
                    if let Some(stack) = machine.output {
                        machine.output = self.survival.inventory.add(stack, &self.items);
                    }
                } else {
                    // Saída não aceita inserção (só retirar/mesclar igual,
                    // que o loose_slot_click já permite).
                    self.loose_slot_click(&mut machine.output, right, |_| false);
                }
            }
        }
        self.tech.machines.insert(pos, machine);
    }

    /// Abre o comércio com um aldeão (botão direito nele).
    fn open_trade(&mut self, villager_id: u64) {
        self.close_ui();
        self.trade_open = Some(villager_id);
        self.furnace_open = None;
        self.chest_open = None;
        self.enchant_open = None;
        self.anvil_open = None;
        self.brewing_open = None;
        self.machine_open = None;
        self.terminal_open = None;
        self.cpu_open = None;
        self.ui_open = true;
        self.mouse_left = false;
        self.mouse_right = false;
        self.breaking.reset();
        self.set_grab(false);
        if let Some(mob) = self.mobs.iter().find(|m| m.id == villager_id) {
            if let Some(data) = mob.villager {
                match data.profession {
                    Some(profession) => println!(
                        "Comercio: {} nivel {} ({}). Clique numa oferta para trocar.",
                        profession.name(),
                        data.level,
                        level_name(data.level)
                    ),
                    None => println!(
                        "Aldeao sem profissao: coloque uma estacao de trabalho perto dele (composteira, rebolo, atril ou suporte de pocoes)."
                    ),
                }
            }
        }
    }

    /// Clique na tela de comércio: oferta executa a troca atômica do
    /// núcleo; slot do inventário move item como nas outras telas.
    fn trade_click(&mut self, villager_id: u64, right_button: bool) {
        let aspect = self
            .gfx
            .as_ref()
            .map(|g| g.config.width as f32 / g.config.height as f32)
            .unwrap_or(16.0 / 9.0);
        let layout = trade_layout(aspect);
        let Some(hit) = trade_hit_test(&layout, self.mouse_ndc) else {
            return;
        };
        match hit {
            TradeHit::Inventory(slot) => {
                let cursor = self.cursor_stack.take();
                self.cursor_stack =
                    self.survival.inventory.click_slot(slot, cursor, right_button, &self.items);
            }
            TradeHit::Offer(index) => {
                if self.cursor_stack.is_some() {
                    println!("Solte o item do cursor antes de comerciar.");
                    return;
                }
                let Some(mob_index) = self.mobs.iter().position(|m| m.id == villager_id)
                else {
                    self.close_ui();
                    return;
                };
                let mut mob = self.mobs[mob_index];
                let Some(mut data) = mob.villager else { return };
                match execute_trade(
                    &mut data,
                    index,
                    &mut self.survival.inventory,
                    &self.items,
                ) {
                    Ok(receipt) => {
                        mob.villager = Some(data);
                        self.mobs[mob_index] = mob;
                        let cost_name = self
                            .items
                            .get(receipt.cost_item)
                            .map(|d| nome_exibido(d.name))
                            .unwrap_or("item");
                        let result_name = self
                            .items
                            .get(receipt.result_item)
                            .map(|d| nome_exibido(d.name))
                            .unwrap_or("item");
                        println!(
                            "Troca feita: {}x {} -> {}x {}.",
                            receipt.cost_count, cost_name, receipt.result_count, result_name
                        );
                        if receipt.leveled_up {
                            println!(
                                "Aldeao subiu para o nivel {} ({})! Ofertas novas destravadas.",
                                data.level,
                                level_name(data.level)
                            );
                        }
                        if receipt.xp > 0 {
                            self.orbs.extend(split_xp_orbs(
                                receipt.xp,
                                mob.pos + Vec3::new(0.0, 1.2, 0.0),
                            ));
                        }
                    }
                    Err(error) => println!("Troca recusada: {}.", error.message()),
                }
            }
        }
    }

    fn take_enchant_menu_stacks(&mut self) -> [Option<ItemStack>; 2] {
        // Só a sessão ativa: estados de mesas legadas ainda não
        // abertas continuam disponíveis no mundo original.
        let state = self.enchant_open.take()
            .and_then(|pos| self.enchanting.remove(&pos))
            .unwrap_or_default();
        [state.item, state.lapis]
    }

    fn open_sign(&mut self,at:IVec3,side:usize){
        let Some(text)=self.world.sign_texts().get(&at).map(|s|s.sides[side].clone())else{return;};
        if self.ui_open{self.close_ui();}
        self.sign_edit=Some(crate::sign::EditSign{at,id:self.world.get_block(at),side,line:0,text});
        self.ui_open=true;self.keys.clear();self.mouse_left=false;self.mouse_right=false;
        self.set_grab(false);
    }
    fn sign_key(&mut self,code:KeyCode,text:Option<&str>)->bool{
        let Some(edit)=self.sign_edit.as_mut()else{return false;};
        match code{
            KeyCode::Escape=>self.close_ui(),
            KeyCode::ArrowUp=>edit.move_line(-1),
            KeyCode::ArrowDown|KeyCode::Enter=>edit.move_line(1),
            KeyCode::Backspace=>edit.backspace(),
            _=>if let Some(text)=text{edit.insert(text);},
        }
        true
    }
    fn close_ui_key(&mut self, key: KeyCode) -> bool {
        if !self.ui_open || !matches!(key, KeyCode::KeyE | KeyCode::Escape) {
            return false;
        }
        self.close_ui();
        true
    }

    /// Fecha a tela devolvendo grade, cursor e os slots temporários da mesa ao inventário (o que não
    /// couber cai no chão, para nunca sumir item) e RECAPTURA o
    /// ponteiro se a volta é para o jogo: fechar inventário/baú/
    /// fornalha/comércio/painel (E, Esc ou fechamento automático)
    /// não pode deixar o mouse solto esperando clique para olhar em
    /// volta (bug do David, 2026-12-12). Quem abre outra tela em
    /// seguida (open_*) solta de novo logo depois; pausa/morte/
    /// título/configurações chamam set_grab(false) por cima, e fora
    /// do Playing nem recaptura (mouse livre nos menus).
    fn close_ui(&mut self) {
        if !self.ui_open {
            return;
        }
        self.ui_open = false;
        self.advancement_screen=None;
        if let Some(edit)=self.sign_edit.take(){
            self.world.set_sign_text(edit.at,edit.id,edit.side,edit.text);
        }
        self.recipe_book = Default::default();
        self.creative_search_focused = false;
        self.jump_double_tap.reset();
        self.furnace_open = None;
        self.chest_open = None;
        self.shulker_box_open = None;
        self.hopper_qa_open = None;
        self.horse_equipment_open = None;
        self.ender_chest_open = None;
        let enchanting_stacks = self.take_enchant_menu_stacks();
        self.anvil_open = None;
        self.brewing_open = None;
        self.machine_open = None;
        self.terminal_open = None;
        self.cpu_open = None;
        self.trade_open = None;
        let returned = crate::crafting::take_menu_stacks(
            &mut self.craft_grid, &mut self.cpu_grid, &mut self.cursor_stack,
        );
        for stack in returned.into_iter().chain(enchanting_stacks.into_iter().flatten()) {
            if let Some(leftover) = self.survival.inventory.add(stack, &self.items) {
                self.drop_stack(leftover, 0.0);
            }
        }
        if should_capture_pointer(self.screen == ShellScreen::Playing, self.ui_open) {
            self.set_grab(true);
        }
    }

    /// A tela aberta é o inventário criativo? (E no criativo, sem
    /// outra tela por cima e sem bancada 3x3 — bancada continua a
    /// tela de crafting comum, e sobrevivência nunca vê o catálogo.)
    fn creative_inventory_open(&self) -> bool {
        self.ui_open
            && self.survival.mode.is_creative()
            && self.craft_grid.width == 2
            && self.craft_grid.height == 2
            && self.furnace_open.is_none()
            && self.chest_open.is_none()
            && self.shulker_box_open.is_none()
            && self.hopper_qa_open.is_none()
            && self.ender_chest_open.is_none()
            && self.horse_equipment_open.is_none()
            && self.enchant_open.is_none()
            && self.anvil_open.is_none()
            && self.brewing_open.is_none()
            && self.machine_open.is_none()
            && self.terminal_open.is_none()
            && self.cpu_open.is_none()
            && self.trade_open.is_none()
    }

    /// Catálogo criativo já filtrado pela busca (nome oficial do
    /// lang quando houver, ou o nosso), na ordem do registro.
    fn creative_filtered(&mut self) -> Arc<[CreativeOffer]> {
        // Registro e idioma são estáveis durante a execução. Só reconstruir
        // o catálogo quando a busca mudar, não a cada quadro/rolagem.
        let tab = self.creative_tab;
        let query = if tab == crate::hud::CreativeTab::Search { &self.creative_search } else { "" };
        if let Some((stored_tab, stored_query, items)) = self.creative_results.as_ref() {
            if *stored_tab == tab && stored_query == query { return Arc::clone(items); }
        }
        let items: Arc<[CreativeOffer]> = crate::hud::creative_tab_offers(&self.items, tab, query, &nome_exibido).into();
        self.creative_results = Some((tab, query.to_owned(), Arc::clone(&items)));
        items
    }

    fn switch_creative_tab(&mut self, tab: crate::hud::CreativeTab, focus_search: bool) {
        use crate::hud::CreativeTab;
        if self.creative_tab != tab {
            self.creative_page = 0;
            self.creative_search.clear();
        }
        self.creative_personal = tab == CreativeTab::Personal;
        self.creative_tab = tab;
        self.creative_search_focused = tab == CreativeTab::Search && focus_search;
    }

    fn creative_tab_icons(&self) -> [SlotView; crate::hud::CREATIVE_TABS.len()] {
        crate::hud::CREATIVE_TABS.map(|tab| self.slot_view(Some(ItemStack::new(&self.items, tab.icon(), 1))))
    }

    /// Clique no inventário criativo: grade pega pilha cheia (direito
    /// pega 1; shift-clique manda direto ao inventário), inventário
    /// move como sempre (shift troca hotbar<->principal), busca foca
    /// e os botões trocam a página. Pegar com outra pilha no cursor
    /// substitui a do cursor, como no menu criativo clássico.
    fn creative_personal_layout(&self) -> crate::hud::CreativePersonalLayout {
        let (w,h)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));
        crate::hud::creative_personal_layout(w,h)
    }

    fn creative_click(&mut self, right_button: bool) {
        let mouse=self.mouse_ndc;
        let inside=|(l,b,r,t):(f32,f32,f32,f32)|mouse.0>=l && mouse.0<=r && mouse.1>=b && mouse.1<=t;
        if self.creative_personal {
            let layout=self.creative_personal_layout();
            if let Some(tab) = crate::hud::creative_tab_hit(layout.items.panel, mouse) {
                if !right_button { self.switch_creative_tab(tab, true); }
            } else if inside(layout.discard) {
                // Só descarta o que está no cursor, por clique explícito.
                self.cursor_stack=None;
            } else {
                self.personal_inventory_click(&layout.items,right_button);
            }
            return;
        }
        let layout = creative_layout(self.aspect());
        if let Some(tab) = crate::hud::creative_tab_hit(layout.panel, mouse) {
            if !right_button { self.switch_creative_tab(tab, true); }
            return;
        }
        let Some(hit) = creative_hit_test(&layout, self.mouse_ndc) else {
            self.creative_search_focused = false;
            return;
        };
        let shift = ui_shift_pressed(self.mod_keys());
        match hit {
            CreativeHit::Search if self.creative_tab == crate::hud::CreativeTab::Search => {
                self.creative_search_focused = true;
            }
            CreativeHit::Search => {}
            CreativeHit::PrevPage => {
                self.creative_search_focused = false;
                self.creative_page = self.creative_page.saturating_sub(1);
            }
            CreativeHit::NextPage => {
                self.creative_search_focused = false;
                let total = self.creative_filtered().len();
                self.creative_page =
                    creative_clamp_page(self.creative_page + 1, total);
            }
            CreativeHit::Catalog(cell) => {
                self.creative_search_focused = false;
                let filtered = self.creative_filtered();
                self.creative_page = creative_clamp_page(self.creative_page, filtered.len());
                let range = creative_page_range(self.creative_page, filtered.len());
                let Some(offer) = filtered.get(range.start + cell).copied() else {
                    return;
                };
                if shift && !right_button {
                    let Some(stack) = offer.pick(None,&self.items,false) else { return; };
                    if let Some(leftover) =
                        self.survival.inventory.add(stack, &self.items)
                    {
                        // Inventário cheio: o resto vai para o cursor
                        // se estiver livre (nunca some sem aviso).
                        if self.cursor_stack.is_none() {
                            self.cursor_stack = Some(leftover);
                        }
                    }
                } else {
                    self.cursor_stack = offer.pick(self.cursor_stack,&self.items,right_button);
                }
            }
            CreativeHit::Inventory(slot) => {
                self.creative_search_focused = false;
                if shift && !right_button {
                    // Shift-clique no inventário: hotbar <-> principal.
                    if let Some(stack) = self.survival.inventory.slots[slot].take() {
                        let target: &mut [Option<ItemStack>] = if slot < 9 {
                            &mut self.survival.inventory.slots[9..36]
                        } else {
                            &mut self.survival.inventory.slots[0..9]
                        };
                        let leftover =
                            crate::item::add_to_slots(target, stack, &self.items);
                        if let Some(leftover) = leftover {
                            self.survival.inventory.slots[slot] = Some(leftover);
                        }
                    }
                } else {
                    let cursor = self.cursor_stack.take();
                    self.cursor_stack = self.survival.inventory.click_slot(
                        slot,
                        cursor,
                        right_button,
                        &self.items,
                    );
                }
            }
        }
    }

    fn drop_stack(&mut self, stack: ItemStack, forward_speed: f32) {
        let dir = self.player.look_dir();
        let pos = self.player.eye() + dir * 0.5;
        let vel = Vec3::new(dir.x * forward_speed, 1.5, dir.z * forward_speed);
        let mut drop = DroppedItem::new(stack, pos, vel);
        drop.pickup_delay = 1.0;
        self.drops.push(drop);
    }

    fn drop_key(&mut self) {
        if !self.ui_open {
            let all = drop_stack_pressed(self.mod_keys());
            self.drop_selected(all);
            return;
        }
        // Com pilha no cursor, Q não atua em outro slot. Nunca recai
        // no slot selecionado da hotbar enquanto um menu está aberto.
        if self.cursor_stack.is_some() {
            return;
        }
        let all = sneak_pressed(self.mod_keys());
        let stack = if let Some(id) = self.horse_equipment_open {
            self.horse_equipment_drop(id, all)
        } else if let Some(pos) = self.ender_chest_open {
            self.ender_chest_drop(pos, all)
        } else if let Some(pos)=self.hopper_qa_open {
            self.hopper_qa_drop(pos,all)
        } else if let Some(pos) = self.shulker_box_open {
            self.shulker_box_drop(pos, all)
        } else if let Some(pos) = self.brewing_open {
            self.brewing_drop(pos, all)
        } else if let Some(pos) = self.furnace_open {
            self.furnace_drop(pos, all)
        } else if let Some(pos) = self.chest_open {
            let Some(view) = world_chest_view(&self.world, pos) else { return };
            let (layout,_)=self.chest_layout_for(view.len()>27);
            match chest_hit_test(&layout, self.mouse_ndc) {
                Some(ChestHit::Chest(slot)) => {
                    let Some((half, local_slot)) = view.locate(slot) else { return };
                    let stack = self.chests.get_mut(&half)
                        .and_then(|chest| take_for_drop(&mut chest.slots[local_slot], all));
                    if stack.is_some() {
                        self.redstone.notify_chest_inventory(&self.world, half);
                    }
                    stack
                }
                Some(ChestHit::Inventory(slot)) => take_for_drop(
                    &mut self.survival.inventory.slots[slot], all,
                ),
                None => None,
            }
        } else {
            if (self.creative_inventory_open() && !self.creative_personal)
                || self.trade_open.is_some() || self.terminal_open.is_some()
                || self.cpu_open.is_some() || self.enchant_open.is_some()
                || self.anvil_open.is_some() || self.machine_open.is_some()
            {
                return;
            }
            let base=self.personal_inventory_base_layout();
            if let Some((_,book))=self.recipe_book_geometry(&base) {
                if self.recipe_book.open && (book.narrow
                    || crate::hud::recipe_book::recipe_book_hit(&book,self.mouse_ndc,true).is_some())
                { return; }
            }
            let layout = if self.creative_inventory_open() {
                self.creative_personal_layout().items
            } else {
                self.personal_inventory_layout()
            };
            match inventory_hit_test(&layout, self.mouse_ndc) {
                Some(UiHit::Inventory(slot)) => take_for_drop(
                    &mut self.survival.inventory.slots[slot], all,
                ),
                Some(UiHit::Craft(cell)) => take_for_drop(&mut self.craft_grid.cells[cell], all),
                Some(UiHit::Armor(i)) => take_for_drop(&mut self.survival.armor[i], all),
                Some(UiHit::Offhand) => take_for_drop(self.survival.offhand_slot_mut(), all),
                // Resultado virtual não pode ser descartado sem efetuar receita.
                Some(UiHit::Output) | None => None,
            }
        };
        if let Some(stack) = stack {
            self.drop_stack(stack, 4.0);
        }
    }

    fn drop_selected(&mut self, all: bool) {
        let slot = self.survival.inventory.selected;
        let Some(stack) = self.survival.inventory.slots[slot] else { return };
        let count = if all { stack.count } else { 1 };
        if self.survival.inventory.consume_from(slot, count) {
            self.drop_stack(ItemStack { count, ..stack }, 4.0);
        }
    }

    /// Clique na tela do suporte de poções. Garrafa é sempre 1 por
    /// slot (conservação: o núcleo transforma a garrafa inteira);
    /// shift-clique manda ingrediente/combustível/garrafa ao slot
    /// certo e devolve do suporte ao inventário.
    fn brewing_layout_for(&self) -> (crate::hud::BrewingLayout, Option<&'static crate::texpack::TexturePack>) {
        let pack=crate::texpack::global().filter(|p|p.hud().brewing_panel.is_some());
        let layout=if pack.is_some() {
            let (w,h)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));
            crate::hud::java_brewing_layout(w,h)
        } else { brewing_layout(self.aspect()) };
        (layout,pack)
    }

    fn brewing_drop(&mut self, pos: IVec3, all: bool) -> Option<ItemStack> {
        if self.world.get_block(pos) != crate::block::BREWING_STAND {
            self.close_ui();
            return None;
        }
        let (layout, _) = self.brewing_layout_for();
        let slot = match brewing_hit_test(&layout, self.mouse_ndc)? {
            BrewingHit::Inventory(i) => &mut self.survival.inventory.slots[i],
            BrewingHit::Ingredient => &mut self.brewing.get_mut(&pos)?.ingredient,
            BrewingHit::Fuel => &mut self.brewing.get_mut(&pos)?.fuel,
            BrewingHit::Bottle(i) => &mut self.brewing.get_mut(&pos)?.bottles[i],
        };
        take_for_drop(slot, all)
    }

    fn brewing_click(&mut self, pos: IVec3, right_button: bool) {
        let (layout,_) = self.brewing_layout_for();
        self.brewing_click_at(pos,&layout,right_button);
    }

    fn brewing_click_at(&mut self, pos:IVec3,layout:&crate::hud::BrewingLayout,right_button:bool) {
        let Some(hit) = brewing_hit_test(layout, self.mouse_ndc) else {
            return;
        };
        let shift = ui_shift_pressed(self.mod_keys());
        match hit {
            BrewingHit::Inventory(slot) => {
                if shift {
                    let Some(stack) = self.survival.inventory.slots[slot] else {
                        return;
                    };
                    let mut state = self.brewing.remove(&pos).unwrap_or_default();
                    let moved = if stack.item == ITEM_BLAZE_POWDER {
                        let fuel_moved = insert_into_slot(&mut state.fuel, stack, &self.items);
                        // Java: combustível tem prioridade. Só tenta o
                        // ingrediente se não moveu nada, não se sobrou.
                        if fuel_moved == 0 {
                            insert_into_slot(&mut state.ingredient, stack, &self.items)
                        } else {
                            fuel_moved
                        }
                    } else if is_brewing_ingredient(stack.item) {
                        insert_into_slot(&mut state.ingredient, stack, &self.items)
                    } else if is_bottle(stack.item) {
                        let mut moved = 0;
                        for bottle in state.bottles.iter_mut() {
                            if bottle.is_none() {
                                *bottle = Some(ItemStack { count: 1, ..stack });
                                moved = 1;
                                break;
                            }
                        }
                        moved
                    } else {
                        0
                    };
                    self.brewing.insert(pos, state);
                    if moved > 0 {
                        self.survival.inventory.consume_from(slot, moved);
                    }
                } else {
                    let cursor = self.cursor_stack.take();
                    self.cursor_stack =
                        self.survival.inventory.click_slot(slot, cursor, right_button, &self.items);
                }
            }
            BrewingHit::Ingredient => {
                if shift {
                    let mut state = self.brewing.remove(&pos).unwrap_or_default();
                    if let Some(stack) = state.ingredient.take() {
                        if let Some(leftover) = self.survival.inventory.add(stack, &self.items) {
                            state.ingredient = Some(leftover);
                        }
                    }
                    self.brewing.insert(pos, state);
                } else {
                    let mut state = self.brewing.remove(&pos).unwrap_or_default();
                    self.loose_slot_click(&mut state.ingredient, right_button, |stack| {
                        is_brewing_ingredient(stack.item)
                    });
                    self.brewing.insert(pos, state);
                }
            }
            BrewingHit::Fuel => {
                if shift {
                    let mut state = self.brewing.remove(&pos).unwrap_or_default();
                    if let Some(stack) = state.fuel.take() {
                        if let Some(leftover) = self.survival.inventory.add(stack, &self.items) {
                            state.fuel = Some(leftover);
                        }
                    }
                    self.brewing.insert(pos, state);
                } else {
                    let mut state = self.brewing.remove(&pos).unwrap_or_default();
                    self.loose_slot_click(&mut state.fuel, right_button, |stack| {
                        stack.item == ITEM_BLAZE_POWDER
                    });
                    self.brewing.insert(pos, state);
                }
            }
            BrewingHit::Bottle(index) => {
                let mut state = self.brewing.remove(&pos).unwrap_or_default();
                if shift {
                    if let Some(stack) = state.bottles[index].take() {
                        if let Some(leftover) = self.survival.inventory.add(stack, &self.items) {
                            state.bottles[index] = Some(leftover);
                        }
                    }
                } else {
                    match (self.cursor_stack, state.bottles[index]) {
                        (None, _) => {
                            self.cursor_stack = state.bottles[index].take();
                        }
                        (Some(cursor), None) if is_bottle(cursor.item) => {
                            // Sempre 1 garrafa no slot, mesmo com pilha
                            // de garrafas vazias no cursor.
                            state.bottles[index] = Some(ItemStack { count: 1, ..cursor });
                            if cursor.count > 1 {
                                self.cursor_stack =
                                    Some(ItemStack { count: cursor.count - 1, ..cursor });
                            } else {
                                self.cursor_stack = None;
                            }
                        }
                        (Some(cursor), Some(_))
                            if is_bottle(cursor.item) && cursor.count == 1 =>
                        {
                            self.cursor_stack = state.bottles[index].replace(cursor);
                        }
                        _ => {}
                    }
                }
                self.brewing.insert(pos, state);
            }
        }
    }

    /// Clique na tela da fornalha, com regra de entrada/combustível/saída.
    fn furnace_layout_for(&self,kind:FurnaceKind)->(crate::hud::FurnaceLayout,Option<&'static crate::texpack::TexturePack>) {
        let pack=crate::texpack::global().filter(|p|p.hud().furnace_panels[usize::from(kind==FurnaceKind::Smoker)].is_some());
        let layout=if pack.is_some() {
            let (w,h)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));
            crate::hud::java_furnace_layout(w,h)
        } else { furnace_layout(self.aspect()) };
        (layout,pack)
    }

    fn furnace_drop(&mut self, pos: IVec3, all: bool) -> Option<ItemStack> {
        let Some(kind) = FurnaceKind::from_block(self.world.get_block(pos)) else {
            self.close_ui();
            return None;
        };
        let (layout, _) = self.furnace_layout_for(kind);
        let hit = furnace_hit_test(&layout, self.mouse_ndc)?;
        let slot = match hit {
            FurnaceHit::Inventory(i) => {
                return take_for_drop(&mut self.survival.inventory.slots[i], all);
            }
            FurnaceHit::Input => &mut self.furnaces.get_mut(&pos)?.input,
            FurnaceHit::Fuel => &mut self.furnaces.get_mut(&pos)?.fuel,
            FurnaceHit::Output => &mut self.furnaces.get_mut(&pos)?.output,
        };
        let dropped = take_for_drop(slot, all)?;
        if hit == FurnaceHit::Output {
            self.claim_furnace_output_xp(pos);
        }
        self.redstone.notify_furnace_inventory(&self.world, pos);
        Some(dropped)
    }

    fn claim_furnace_output_xp(&mut self, pos: IVec3) {
        if let Some(furnace) = self.furnaces.get_mut(&pos) {
            let xp = furnace.claim_player_xp(self.world.seed, pos, &mut self.survival.use_counter);
            if xp > 0 {
                let at = self.player.pos + Vec3::new(0.0, 0.5, 0.0);
                self.orbs.extend(split_xp_orbs(xp, at));
            }
        }
    }

    fn furnace_click(&mut self, pos: IVec3, right_button: bool) {
        let Some(kind) = FurnaceKind::from_block(self.world.get_block(pos)) else {
            self.close_ui();
            return;
        };
        let (layout,_)=self.furnace_layout_for(kind);
        self.furnace_click_at(pos,kind,&layout,right_button);
    }

    fn furnace_click_at(&mut self,pos:IVec3,kind:FurnaceKind,layout:&crate::hud::FurnaceLayout,right_button:bool) {
        let Some(hit) = furnace_hit_test(layout, self.mouse_ndc) else {
            return;
        };
        let shift = ui_shift_pressed(self.mod_keys());
        let initial=self.furnaces.get(&pos).map(FurnaceState::inventory_slots).unwrap_or([None;3]);
        match hit {
            FurnaceHit::Inventory(slot) => {
                if shift && self.cursor_stack.is_none() {
                    let mut furnace = self.furnaces.get(&pos).copied().unwrap_or_default();
                    if furnace.quick_move_from_inventory(kind, &mut self.survival.inventory, slot, &self.items)
                        && furnace.inventory_slots() != initial
                    {
                        self.furnaces.insert(pos, furnace);
                    }
                } else {
                    let cursor = self.cursor_stack.take();
                    self.cursor_stack =
                        self.survival.inventory.click_slot(slot, cursor, right_button, &self.items);
                }
            }
            FurnaceHit::Input | FurnaceHit::Fuel | FurnaceHit::Output => {
                if !shift {
                    if let Some(cursor) = self.cursor_stack {
                        let allowed = match hit {
                            FurnaceHit::Input => kind.recipe(cursor.item).is_some(),
                            FurnaceHit::Fuel => is_furnace_fuel(cursor.item),
                            _ => true, // saída tratada como somente extração abaixo
                        };
                        if !allowed {
                            return;
                        }
                    }
                }
                let before = self
                    .furnaces
                    .get(&pos)
                    .and_then(|f| f.output)
                    .map(|o| o.count)
                    .unwrap_or(0);
                let before_item = self.furnaces.get(&pos).and_then(|f| f.output).map(|o| o.item);
                {
                    let furnace = self.furnaces.entry(pos).or_insert_with(FurnaceState::new);
                    let slot = match hit {
                        FurnaceHit::Input => &mut furnace.input,
                        FurnaceHit::Fuel => &mut furnace.fuel,
                        _ => &mut furnace.output,
                    };
                    if shift {
                        // Produto já fabricado: transferência parcial
                        // deixa o restante no slot, não no cursor/chão.
                        crate::storage::shift_transfer(
                            std::slice::from_mut(slot), 0,
                            &mut self.survival.inventory.slots, &self.items,
                        );
                    } else {
                        let cursor = self.cursor_stack.take();
                        self.cursor_stack = if hit == FurnaceHit::Output {
                            crate::item::take_result_slot(slot, cursor, right_button, &self.items)
                        } else {
                            crate::item::click_stack_slot(slot, cursor, right_button, &self.items)
                        };
                    }
                }
                // Retirou resultado: o XP guardado sai em orbes.
                if hit == FurnaceHit::Output && before > 0 {
                    let after = self
                        .furnaces
                        .get(&pos)
                        .and_then(|f| f.output)
                        .filter(|o| Some(o.item) == before_item)
                        .map(|o| o.count)
                        .unwrap_or(0);
                    if after < before {
                        self.claim_furnace_output_xp(pos);
                    }
                }
            }
        }
        let final_slots=self.furnaces.get(&pos).map(FurnaceState::inventory_slots).unwrap_or([None;3]);
        if initial!=final_slots {
            self.redstone.notify_furnace_inventory(&self.world,pos);
        }
    }

    /// Clique na tela do baú, com shift-clique movendo a pilha inteira
    /// entre baú e inventário.
    fn chest_layout_for(&self,double:bool)->(crate::hud::ChestLayout,Option<&'static crate::texpack::TexturePack>) {
        let pack=crate::texpack::global().filter(|p|p.hud().chest_panels[usize::from(double)].is_some());
        let layout=if pack.is_some() {
            let (w,h)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));
            crate::hud::java_chest_layout(w,h,double)
        } else { chest_layout_sized(self.aspect(),double) };
        (layout,pack)
    }

    fn chest_click(&mut self, pos: IVec3, right_button: bool) {
        let Some(view) = world_chest_view(&self.world,pos) else {
            self.close_ui();
            return;
        };
        let (layout,_)=self.chest_layout_for(view.len()>27);
        self.chest_click_at(pos,view,&layout,right_button);
    }

    fn chest_click_at(&mut self,pos:IVec3,view:crate::storage::ChestView,layout:&crate::hud::ChestLayout,right_button:bool) {
        let Some(hit) = chest_hit_test(layout,self.mouse_ndc) else { return; };
        let shift = ui_shift_pressed(self.mod_keys());
        match hit {
            ChestHit::Chest(slot) if shift => {
                if view.shift_to_inventory(&mut self.chests,slot,&mut self.survival.inventory.slots,&self.items) {
                    self.redstone.notify_chest_inventory(&self.world, pos);
                }
            }
            ChestHit::Inventory(slot) if shift => {
                if view.shift_from_inventory(&mut self.chests,&mut self.survival.inventory.slots,slot,&self.items) {
                    self.redstone.notify_chest_inventory(&self.world, pos);
                }
            }
            ChestHit::Chest(slot) => {
                let old_cursor = self.cursor_stack.take();
                self.cursor_stack=view.click(&mut self.chests,slot,old_cursor,right_button,&self.items);
                if self.cursor_stack != old_cursor {
                    self.redstone.notify_chest_inventory(&self.world, pos);
                }
            }
            ChestHit::Inventory(slot) => {
                self.cursor_stack=self.survival.inventory.click_slot(slot,self.cursor_stack.take(),right_button,&self.items);
            }
        }
    }

    fn aspect(&self) -> f32 {
        self.gfx
            .as_ref()
            .map(|g| g.config.width as f32 / g.config.height as f32)
            .unwrap_or(16.0 / 9.0)
    }

    fn personal_inventory_layout(&self) -> crate::hud::InventoryLayout {
        let base=self.personal_inventory_base_layout();
        self.recipe_book_geometry(&base).map(|(inv,_)|inv).unwrap_or(base)
    }

    fn recipe_book_geometry(&self, base:&crate::hud::InventoryLayout)
        -> Option<(crate::hud::InventoryLayout,crate::hud::recipe_book::BookLayout)>
    {
        if !base.java_crafting && base.equipment.is_none() { return None; }
        let w=self.gfx.as_ref().map_or(1280,|g|g.config.width);
        Some(crate::hud::recipe_book::recipe_book_layout(w,base,self.recipe_book.open))
    }

    fn observe_qa_advancement(&mut self,event:crate::advancement::Event<'_>){
        let Some(session)=&mut self.advancement_session else{return;};
        let live=crate::vanilla_data::global().map(|data|&data.advancements);
        #[cfg(test)]
        let live=self.advancement_fixture.as_ref().or(live);
        let Some(catalog)=live else{return;};
        for a in session.progress.observe_xp(catalog,event,&mut self.survival.experience){
            crate::diag::info(&format!("QA avanço completo: {}",a.id));
            if let (Some(data),Some(pack))=(crate::vanilla_data::global(),crate::texpack::global()){
                if let Some(toast)=crate::hud::recipe_book::AdvancementToast::from_local(a,data,&self.items,pack){
                    self.advancement_toasts.push(toast,Instant::now());
                }
            }
        }
    }
    fn qa_craft_key(&self)->Option<String>{
        if self.advancement_session.is_none(){return None;}
        let data=crate::vanilla_data::global();
        #[cfg(test)]
        let data=self.advancement_recipe_fixture.as_ref().or(data);
        let recipe=self.craft_grid.matched_recipe(&self.recipes)?;
        let [key]=data?.local_recipe_keys(recipe) else{return None;};
        Some(key.clone())
    }
    fn observe_qa_craft(&mut self,key:Option<&str>){
        if let Some(key)=key{self.observe_qa_advancement(crate::advancement::Event::RecipeCrafted(key));}
    }

    fn observe_qa_inventory_advancements(&mut self,dt:f32,flush:bool){
        let Some(session)=&mut self.advancement_session else{return;};
        let Some((inventory,mut changed))=session.inventory_changes(&self.survival,&self.items,dt,flush)else{return;};
        while changed!=0{
            let i=changed.trailing_zeros()as usize;changed&=changed-1;
            self.observe_qa_advancement(crate::advancement::Event::InventoryChanged{changed:inventory.slots[i].as_ref(),inventory:&inventory});
        }
    }
    fn observe_recipe_discovery(&mut self) {
        if self.survival.mode.is_creative(){return;}
        let mut grants=Vec::new();
        let granted=if self.advancement_session.is_some(){
            self.recipe_discovery.observe_with_grants(&self.survival.inventory,|id|grants.push(id.to_owned()))
        }else{self.recipe_discovery.observe(&self.survival.inventory)};
        if granted{self.recipe_book.invalidate();self.recipe_notice=Some(Instant::now());}
        for id in &grants{self.observe_qa_advancement(crate::advancement::Event::RecipeUnlocked(id));}
    }

    fn refresh_recipe_book(&mut self) {
        self.observe_recipe_discovery();
        self.recipe_book.refresh(&self.recipes,&self.survival.inventory,&self.craft_grid,&self.items,
            self.recipe_discovery.allowed.as_deref());
        let pages=self.recipe_book.available.len().div_ceil(crate::hud::recipe_book::BOOK_PAGE_SIZE).max(1);
        self.recipe_book.page=self.recipe_book.page.min(pages-1);
    }

    fn recipe_book_click(&mut self, layout:&crate::hud::recipe_book::BookLayout, right_button:bool) -> bool {
        use crate::hud::recipe_book::{recipe_book_hit_tabs, BookHit, BOOK_CATEGORIES, BOOK_PAGE_SIZE};
        let tabs=crate::vanilla_data::global().is_some_and(|data|data.has_recipe_categories());
        let hit=recipe_book_hit_tabs(layout,self.mouse_ndc,self.recipe_book.open,tabs);
        if right_button { return hit.is_some() || self.recipe_book.open && layout.narrow; }
        self.recipe_book.search_focused=hit==Some(BookHit::Search);
        match hit {
            Some(BookHit::Toggle) => { self.recipe_book.open=!self.recipe_book.open; }
            Some(BookHit::Search) => {}
            Some(BookHit::Tab(i)) => {
                self.recipe_book.category=BOOK_CATEGORIES[i];
                self.recipe_book.page=0;
                self.recipe_book.invalidate();
            }
            Some(BookHit::Filter) => {
                self.recipe_book.only_craftable=!self.recipe_book.only_craftable;
                self.recipe_book.page=0;
                self.recipe_book.invalidate();
            }
            Some(BookHit::Previous) => self.recipe_book.page=self.recipe_book.page.saturating_sub(1),
            Some(BookHit::Next) => {
                self.recipe_book.page+=1;
                self.refresh_recipe_book();
            }
            Some(BookHit::Recipe(cell)) => {
                self.refresh_recipe_book();
                let n=self.recipe_book.page*BOOK_PAGE_SIZE+cell;
                if let Some(&i)=self.recipe_book.available.get(n).filter(|i|self.recipe_book.craftable.contains(i)) {
                    let recipe=&self.recipes[i];
                    let placed=if ui_shift_pressed(self.mod_keys()) {
                        crate::crafting::book::replace_max(
                            recipe,&mut self.craft_grid,&mut self.survival.inventory,&self.items).is_ok()
                    } else {
                        crate::crafting::book::replace_once(
                            recipe,&mut self.craft_grid,&mut self.survival.inventory,&self.items).is_ok()
                    };
                    // Em janela pequena a grade reaparece após escolher a receita.
                    if placed && layout.narrow { self.recipe_book.open=false; }
                }
            }
            Some(BookHit::Panel) => {}
            None if self.recipe_book.open && layout.narrow => { self.recipe_book.open=false; }
            None => return false,
        }
        true
    }

    fn recipe_book_key(&mut self,code:KeyCode,text:Option<&str>)->bool {
        if !self.ui_open || !self.recipe_book.open || !self.recipe_book.search_focused { return false; }
        match code {
            KeyCode::Escape => self.close_ui(),
            KeyCode::Enter => self.recipe_book.search_focused=false,
            KeyCode::Backspace => self.recipe_book.edit_search(None),
            KeyCode::Space => self.recipe_book.edit_search(Some(" ")),
            _ => {
                if let Some(text)=text { self.recipe_book.edit_search(Some(text)); }
                else if let Some(ch)=key_char(code) {
                    let mut utf8=[0u8;4];
                    self.recipe_book.edit_search(Some(ch.encode_utf8(&mut utf8)));
                }
            }
        }
        true
    }

    fn personal_inventory_base_layout(&self) -> crate::hud::InventoryLayout {
        if !self.survival.mode.is_creative() {
            if let Some(hud)=crate::texpack::hud_sprites() {
                let (w,h)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));
                match (self.craft_grid.width,self.craft_grid.height) {
                    (2,2) if hud.inventory_panel.is_some()=>return crate::hud::java_inventory_layout(w,h),
                    (3,3) if hud.crafting_panel.is_some()=>return crate::hud::java_crafting_layout(w,h),
                    _=>{}
                }
            }
        }
        inventory_layout(self.aspect(),self.craft_grid.width,self.craft_grid.height)
    }

    fn personal_equipment_click(&mut self, armor_index: Option<usize>, right_button: bool) {
        if let Some(i) = armor_index {
            if self.cursor_stack.is_some_and(|s| !self.items.get(s.item)
                .and_then(|d| d.armor).is_some_and(|a| a.slot as usize == i))
            {
                return;
            }
            let mut equipped = self.survival.armor[i];
            self.loose_slot_click(&mut equipped, right_button, |_| true);
            self.survival.armor[i] = equipped;
        } else {
            let mut equipped = self.survival.offhand();
            if self.cursor_stack.is_some_and(|s| !crate::item::persistable_stack(s, &self.items)) {
                return;
            }
            self.loose_slot_click(&mut equipped, right_button, |_| true);
            *self.survival.offhand_slot_mut() = equipped;
            self.viewmodel.trigger_equip();
        }
    }

    /// Clique genérico num slot solto (mesa/bigorna), com regra de
    /// aceitação do cursor.
    fn loose_slot_click(
        &mut self,
        slot: &mut Option<ItemStack>,
        right_button: bool,
        accept: impl Fn(ItemStack) -> bool,
    ) {
        if let Some(cursor) = self.cursor_stack {
            let merging = slot.map(|c| c.item) == Some(cursor.item);
            if !merging && !accept(cursor) {
                return;
            }
        }
        let mut holder = Inventory::new();
        holder.slots[0] = *slot;
        let cursor = self.cursor_stack.take();
        self.cursor_stack = holder.click_slot(0, cursor, right_button, &self.items);
        *slot = holder.slots[0];
    }

    /// Clique na mesa: item só encantável, lápis só lápis, opção aplica.
    fn enchant_layout_for(&self) -> (crate::hud::EnchantLayout, Option<&'static crate::texpack::TexturePack>) {
        let pack=crate::texpack::global().filter(|p|p.hud().enchant_panel.is_some());
        let layout=if pack.is_some() {
            let (w,h)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));
            crate::hud::java_enchant_layout(w,h)
        } else { enchant_layout(self.aspect()) };
        (layout,pack)
    }


    fn enchant_option_views(
        &self, pos: IVec3, state: EnchantingState,
    ) -> ([Option<EnchantOptionView>; 3], u32) {
        let mut views = [None, None, None];
        let power = bookshelf_power(&self.world, pos);
        let Some(item) = state.item else { return (views,power) };
        let lapis_have = state.lapis.filter(|s| s.item == ITEM_LAPIS).map_or(0, |s| s.count);
        for option in enchant_options(self.survival.enchant_seed, pos, item, power, &self.items) {
            views[option.slot] = Some(EnchantOptionView {
                label: format!("{} {}", option.primary.def().short, option.primary_level),
                requirement: option.requirement,
                cost: option.level_cost,
                affordable: self.survival.mode.is_creative()
                    || (self.survival.experience.level >= option.requirement
                        && lapis_have as u32 >= option.lapis_cost),
            });
        }
        (views,power)
    }

    fn enchant_click(&mut self, pos: IVec3, right_button: bool) {
        let (layout,_) = self.enchant_layout_for();
        self.enchant_click_at(pos,&layout,right_button);
    }

    fn enchant_click_at(&mut self, pos:IVec3, layout:&crate::hud::EnchantLayout, right_button:bool) {
        let Some(hit) = enchant_hit_test(layout, self.mouse_ndc) else { return };
        match hit {
            EnchantHit::Inventory(slot) => {
                let cursor = self.cursor_stack.take();
                self.cursor_stack =
                    self.survival.inventory.click_slot(slot, cursor, right_button, &self.items);
            }
            EnchantHit::Item => {
                if let Some(cursor) = self.cursor_stack {
                    if !is_enchantable(cursor, &self.items) {
                        return;
                    }
                }
                let mut state = self.enchanting.remove(&pos).unwrap_or_default();
                if let Some(mut cursor) = self.cursor_stack.filter(|s| s.item == crate::item::ITEM_BOOK) {
                    if state.item.is_none() {
                        state.item = Some(ItemStack { count: 1, ..cursor });
                        cursor.count -= 1;
                        self.cursor_stack = (cursor.count > 0).then_some(cursor);
                    } else if cursor.count == 1
                        && state.item.is_some_and(|s| s.item != crate::item::ITEM_BOOK)
                    {
                        self.loose_slot_click(&mut state.item, right_button, |_| true);
                    }
                } else {
                    self.loose_slot_click(&mut state.item, right_button, |_| true);
                }
                self.enchanting.insert(pos, state);
            }
            EnchantHit::Lapis => {
                let mut state = self.enchanting.remove(&pos).unwrap_or_default();
                self.loose_slot_click(&mut state.lapis, right_button, |stack| {
                    stack.item == ITEM_LAPIS
                });
                self.enchanting.insert(pos, state);
            }
            EnchantHit::Option(index) => {
                let power = bookshelf_power(&self.world, pos);
                let Some(state) = self.enchanting.get(&pos).copied() else { return };
                let Some(item) = state.item else { return };
                let options = enchant_options(
                    self.survival.enchant_seed,
                    pos,
                    item,
                    power,
                    &self.items,
                );
                let Some(option) = options.into_iter().find(|option| option.slot == index) else { return };
                let mut state = state;
                let creative = self.survival.mode.is_creative();
                if apply_enchant_option(
                    &mut state,
                    &option,
                    &mut self.survival.experience,
                    &mut self.survival.enchant_seed,
                    creative,
                )
                .is_some()
                {
                    println!(
                        "Encantou: {} (custo {} niveis + {} lapis)",
                        option
                            .result
                            .iter()
                            .map(|(e, l)| format!("{} {}", e.def().name, l))
                            .collect::<Vec<_>>()
                            .join(", "),
                        option.level_cost,
                        option.lapis_cost
                    );
                    self.enchanting.insert(pos, state);
                    if let Some(item)=state.item{
                        self.observe_qa_advancement(crate::advancement::Event::Enchanted{
                            item:&item,levels:option.level_cost,
                        });
                    }
                } else {
                    println!(
                        "Sem nivel/lapis: precisa nivel {} e {} lapis (voce: nivel {}).",
                        option.requirement,
                        option.lapis_cost,
                        self.survival.experience.level
                    );
                }
            }
        }
    }

    /// Clique na bigorna: esquerda/direita livres, saída aplica o
    /// trabalho (reparo/combinação/renomear) e pode desgastar a bigorna.
    fn anvil_layout_for(&self) -> (crate::hud::AnvilLayout, Option<&'static crate::texpack::TexturePack>) {
        let pack = crate::texpack::global().filter(|p| p.hud().anvil_panel.is_some());
        let layout = if pack.is_some() {
            let (w,h)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));
            crate::hud::java_anvil_layout(w,h)
        } else { anvil_layout(self.aspect()) };
        (layout,pack)
    }

    fn anvil_key(&mut self, code: KeyCode, text: Option<&str>) -> bool {
        let Some(pos) = self.anvil_open else { return false };
        if code == KeyCode::Escape { return false; }
        let Some(state) = self.anvils.get_mut(&pos).filter(|state| state.left.is_some())
            else { return code != KeyCode::KeyE };
        if code == KeyCode::Backspace {
            state.rename.pop();
        } else if let Some(text) = text {
            crate::item::append_item_name(&mut state.rename, text);
        } else if let Some(ch) = key_char(code) {
            crate::item::append_item_name(&mut state.rename, ch.to_ascii_lowercase().encode_utf8(&mut [0;4]));
        }
        true
    }

    fn anvil_click(&mut self, pos: IVec3, right_button: bool) {
        let (layout,_) = self.anvil_layout_for();
        self.anvil_click_at(pos,&layout,right_button);
    }

    fn anvil_click_at(&mut self, pos: IVec3, layout: &crate::hud::AnvilLayout, right_button: bool) {
        let Some(hit) = anvil_hit_test(layout, self.mouse_ndc) else { return };
        match hit {
            AnvilHit::Inventory(slot) => {
                let cursor = self.cursor_stack.take();
                self.cursor_stack =
                    self.survival.inventory.click_slot(slot, cursor, right_button, &self.items);
            }
            AnvilHit::Left => {
                let mut state = self.anvils.remove(&pos).unwrap_or_default();
                let before = state.left;
                self.loose_slot_click(&mut state.left, right_button, |_| true);
                if state.left != before { state.rename.clear(); }
                self.anvils.insert(pos, state);
            }
            AnvilHit::Right => {
                let mut state = self.anvils.remove(&pos).unwrap_or_default();
                self.loose_slot_click(&mut state.right, right_button, |_| true);
                self.anvils.insert(pos, state);
            }
            AnvilHit::Output => {
                if self.cursor_stack.is_some() {
                    return;
                }
                let creative = self.survival.mode.is_creative();
                let mut state = self.anvils.remove(&pos).unwrap_or_default();
                let quick_move = !right_button && ui_shift_pressed(self.mod_keys());
                // Reserve a pilha inteira antes de gastar XP, entradas ou
                // desgaste. A cópia só existe neste clique, nunca no frame.
                let mut destination = None;
                if quick_move {
                    if let Some(preview) = state.preview(&self.items) {
                        let mut inventory = self.survival.inventory.clone();
                        if inventory.add(preview.output, &self.items).is_some() {
                            self.anvils.insert(pos, state);
                            return;
                        }
                        destination = Some(inventory);
                    }
                }
                match state.apply(&mut self.survival.experience, creative, &self.items) {
                    Some(output) => {
                        if let Some(inventory) = destination {
                            self.survival.inventory = inventory;
                        } else {
                            self.cursor_stack = Some(output);
                        }
                        // Desgaste clássico: 12% por uso.
                        let roll = (self.survival.use_counter.wrapping_mul(0x9E37_79B9) % 1000) as f32 / 1000.0;
                        self.survival.use_counter += 1;
                        let broke = wear_anvil(&mut self.world, pos, roll);
                        self.queue_affected(pos);
                        if broke {
                            println!("A bigorna quebrou de tanto uso.");
                            for stack in state.take_contents() {
                                let center = Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, pos.z as f32 + 0.5);
                                self.drops.push(DroppedItem::new(stack, center, Vec3::new(0.0, 2.0, 0.0)));
                            }
                            self.close_ui();
                            return;
                        }
                    }
                    None => {
                        if let Some(preview) = state.preview(&self.items) {
                            if preview.level_cost > ANVIL_MAX_COST && !creative {
                                println!("Caro demais: {} niveis (teto {}).", preview.level_cost, ANVIL_MAX_COST);
                            } else {
                                println!(
                                    "Sem nivel: custa {} (voce: {}).",
                                    preview.level_cost, self.survival.experience.level
                                );
                            }
                        }
                    }
                }
                self.anvils.insert(pos, state);
            }
        }
    }

    /// Clique na tela de inventário/crafting.
    fn ui_click(&mut self, right_button: bool) {
        if let Some(screen)=&mut self.advancement_screen{
            if !right_button{
                let (w,h)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));
                screen.press(w,h,self.mouse_ndc);
            }
            return;
        }
        if self.sign_edit.is_some(){
            let (x,y)=self.mouse_ndc;let p=crate::hud::SIGN_DONE;
            if !right_button&&(p.0..=p.2).contains(&x)&&(p.1..=p.3).contains(&y){self.close_ui();}
            return;
        }
        self.audio.play(Sound::UiClick, 0.7);
        if let Some(id) = self.horse_equipment_open {
            self.horse_equipment_click(id, right_button);
            return;
        }
        if let Some(pos) = self.ender_chest_open {
            self.ender_chest_click(pos, right_button);
            return;
        }
        if let Some(pos) = self.hopper_qa_open {
            self.hopper_qa_click(pos,right_button);
            return;
        }
        if let Some(pos) = self.shulker_box_open {
            self.shulker_box_click(pos,right_button);
            return;
        }
        if let Some(villager_id) = self.trade_open {
            self.trade_click(villager_id, right_button);
            return;
        }
        if let Some(pos) = self.terminal_open {
            self.terminal_click(pos, right_button);
            return;
        }
        if let Some(pos) = self.cpu_open {
            self.cpu_click(pos, right_button);
            return;
        }
        if let Some(pos) = self.enchant_open {
            self.enchant_click(pos, right_button);
            return;
        }
        if let Some(pos) = self.anvil_open {
            self.anvil_click(pos, right_button);
            return;
        }
        if let Some(pos) = self.machine_open {
            let shift = ui_shift_pressed(self.mod_keys());
            self.machine_click(pos, right_button, shift);
            return;
        }
        if let Some(pos) = self.chest_open {
            self.chest_click(pos, right_button);
            return;
        }
        if let Some(pos) = self.brewing_open {
            self.brewing_click(pos, right_button);
            return;
        }
        if let Some(pos) = self.furnace_open {
            self.furnace_click(pos, right_button);
            return;
        }
        if self.creative_inventory_open() {
            self.creative_click(right_button);
            return;
        }
        let base=self.personal_inventory_base_layout();
        self.personal_inventory_screen_click(&base,right_button);
    }

    fn personal_inventory_screen_click(&mut self,base:&crate::hud::InventoryLayout,right_button:bool) {
        if let Some((layout,book))=self.recipe_book_geometry(base) {
            if !self.recipe_book_click(&book,right_button) {
                self.personal_inventory_click(&layout,right_button);
            }
        } else {
            self.personal_inventory_click(base,right_button);
        }
    }

    fn personal_inventory_click(&mut self, layout: &crate::hud::InventoryLayout, right_button: bool) {
        let Some(hit) = inventory_hit_test(layout, self.mouse_ndc) else {
            return;
        };
        match hit {
            UiHit::Inventory(slot) => {
                let cursor = self.cursor_stack.take();
                self.cursor_stack =
                    self.survival.inventory.click_slot(slot, cursor, right_button, &self.items);
            }
            UiHit::Craft(cell) => {
                // Mesma lógica de pilha do inventário, numa grade solta.
                let mut holder = Inventory::new();
                holder.slots[0] = self.craft_grid.cells[cell];
                let cursor = self.cursor_stack.take();
                self.cursor_stack = holder.click_slot(0, cursor, right_button, &self.items);
                self.craft_grid.cells[cell] = holder.slots[0];
            }
            UiHit::Armor(i) => self.personal_equipment_click(Some(i), right_button),
            UiHit::Offhand => self.personal_equipment_click(None, right_button),
            UiHit::Output => {
                if self.shulker_recipe_slots().is_some() {
                    self.take_shulker_recipe(!right_button && ui_shift_pressed(self.mod_keys()));
                    return;
                }
                if !right_button && ui_shift_pressed(self.mod_keys()) {
                    if self.advancement_session.is_some(){
                        let data=crate::vanilla_data::global();
                        #[cfg(test)]
                        let data=self.advancement_recipe_fixture.as_ref().or(data);
                        let mut made=Vec::<String>::new();
                        let drops=self.craft_grid.quick_move_output_observed(
                            &mut self.survival.inventory,&self.recipes,&self.items,|recipe|{
                                if let Some(data)=data{
                                    if let [key]=data.local_recipe_keys(recipe){
                                        if !made.contains(key){made.push(key.clone());}
                                    }
                                }
                            });
                        for left in drops{self.drop_stack(left,0.);}
                        for id in &made{self.observe_qa_craft(Some(id));}
                    }else{
                        for left in self.craft_grid.quick_move_output(
                            &mut self.survival.inventory, &self.recipes, &self.items,
                        ){self.drop_stack(left,0.);}
                    }
                    return;
                }
                // Produz para o cursor (fundindo se for o mesmo item) ou
                // direto para o inventário com botão direito.
                let Some(preview) = self.craft_grid.preview(&self.recipes, &self.items) else {
                    return;
                };
                let qa_craft_key=self.qa_craft_key();
                if right_button {
                    if self.survival.inventory.room_for(&preview, &self.items) >= preview.count {
                        if let Some(result) = self.craft_grid.craft_once_with_remainders(&self.recipes, &self.items)
                        {
                            if let Some(left) = self.survival.inventory.add(result.output, &self.items) {
                                self.drop_stack(left, 0.0);
                            }
                            self.return_craft_overflow(result.overflow);
                            self.observe_qa_craft(qa_craft_key.as_deref());
                        }
                    }
                } else {
                    let fits_cursor = match self.cursor_stack {
                        None => true,
                        Some(cursor) => {
                            cursor.item == preview.item
                                && cursor.count + preview.count
                                    <= self.items.max_stack(preview.item)
                        }
                    };
                    if fits_cursor {
                        if let Some(result) = self.craft_grid.craft_once_with_remainders(&self.recipes, &self.items)
                        {
                            match self.cursor_stack.as_mut() {
                                Some(cursor) => cursor.count += result.output.count,
                                None => self.cursor_stack = Some(result.output),
                            }
                            self.return_craft_overflow(result.overflow);
                            self.observe_qa_craft(qa_craft_key.as_deref());
                        }
                    }
                }
            }
        }
    }

    fn return_craft_overflow(&mut self, overflow: Vec<ItemStack>) {
        for stack in overflow {
            if let Some(left) = self.survival.inventory.add(stack, &self.items) {
                self.drop_stack(left, 0.0);
            }
        }
    }

    fn toggle_mode(&mut self) {
        if self.shulker_session.is_some() { return; }
        self.eating.cancel();
        self.shield.cancel();
        self.bow_draw.cancel();
        self.survival.mode = self.survival.mode.toggle();
        self.jump_double_tap.reset();
        self.creative_search_focused = false;
        if self.survival.mode == GameMode::Survival {
            self.player.flying = false;
        }
        self.fall_peak_y = self.player.pos.y;
        println!("Modo: {}", self.survival.mode.name());
    }


    /// Limpa streaming/mesh/GPU e carrega a área ao redor do jogador
    /// (troca de dimensão e carregar save).
    fn reset_streaming_around_player(&mut self) {
        self.entity_scratch = Vec::new();
        #[cfg(feature = "qa-cat-arena")]
        { self.cat_qa = None; }
        // O bando natural permanece arquivado na superfície ao atravessar
        // um portal. Carregar outro save substitui o encontro explicitamente.
        if !self.phantom_qa.as_ref().is_some_and(|e| e.is_natural()) {
            self.phantom_qa = None;
        }
        self.phantom_clock_trial=None;
        // Nova época: geração/mesh ainda em voo da dimensão anterior
        // (ou do save anterior) são descartadas ao chegar. Âncoras
        // de copa idem: são coordenadas do mundo/dimensão anterior.
        self.amb_copas.clear();
        self.fishing = crate::fishing::Fishing::new(self.base_seed);
        self.fish_acc = 0.0;
        self.fishing_use_elapsed = None;
        self.campfire_view.clear();
        self.falling.suspend_all();
        self.stream_epoch = self.stream_epoch.wrapping_add(1);
        #[cfg(feature = "experimental-mesh-sections-app")]
        if let Some(state)=&mut self.mesh_partial {state.gate.reset_epoch(self.stream_epoch);}
        self.streamer = ChunkStreamer::new(StreamConfig {
            radius: self.config.radius,
            unload_margin: 1,
            load_budget: self.config.load_budget,
        });
        if let Some(gfx) = &mut self.gfx {
            gfx.clear_chunks();
        }
        self.mesh_queue.clear();
        self.mesh_queued.clear();
        self.mesh_version.clear();
        self.mesh_ready.clear();
        self.fluids.clear_reopened_chunk_interiors();
        let center = ChunkPos::from_world(
            self.player.pos.x.floor() as i32,
            self.player.pos.z.floor() as i32,
        );
        if let Some(profile)=&self.city_profile {
            if self.world.dimension==Dimension::Final {
                let bound=profile.bind_end_world(&mut self.world);
                debug_assert!(bound.is_ok());
            }
        }
        self.ensure_inner_gateway();
        for pos in self.streamer.prime(&mut self.world, center, 2) {
            self.check_chorus_support_on_arrival(pos);
            self.falling.loaded(&self.world, pos);
            self.fluids.notify_primed_chunk_border(&self.world, pos);
            self.fluids.notify_reopened_chunk_interior(&self.world, pos);
            self.horses.spawn_chunk(&self.world, pos);
            self.campfire_view.load(&self.world,pos);
            self.cod.spawn_chunk(&self.world,pos);
            self.queue_mesh(pos);
        }
        if let Some(profile)=&self.city_profile {
            profile.accept_resident_sentries(&self.world,&mut self.endgame);
        }
    }

    fn replace_city_profile(&mut self, profile: Option<save::end_city_profile::CityProfile>) {
        // Pools duram uma sessão inteira, nunca reaproveitam resultados
        // de outro save da mesma seed se um dos dois é opt-in.
        if let Some(session)=&profile {
            self.generation=session.generation_pool(3);
        } else if self.city_profile.is_some() {
            self.generation=GenerationPool::new(3);
        }
        self.city_profile=profile;
        self.reload_city_banners();
    }

    fn reload_city_banners(&mut self) {
        self.city_banners=city_banner::BannerScene::default();
        let Some(profile)=self.city_profile.as_ref() else { return; };
        let Some(gfx)=self.gfx.as_ref() else { return; };
        let Some((texture,first,limit))=gfx.banner_atlas.as_ref() else { return; };
        let plan=profile.plan();
        if plan.banners().next().is_none() { return; }
        let Some(path)=std::env::var_os("TECHCRAFT_JAVA_REF") else {
            crate::diag::warn("estandartes do End: JAR local não indicado no perfil de QA");
            return;
        };
        let mut mip_scratch=crate::texture::MipScratch::new();
        let result=city_banner::BannerScene::load(Path::new(&path),plan.banners(),*first,*limit,|tile,pixels| {
            mip_scratch.visit(pixels,0,|level,side,data| gfx.queue.write_texture(
                wgpu::ImageCopyTexture {texture,mip_level:level,
                    origin:wgpu::Origin3d {x:0,y:0,z:tile},aspect:wgpu::TextureAspect::All},
                data,wgpu::ImageDataLayout {offset:0,bytes_per_row:Some(side*4),rows_per_image:None},
                wgpu::Extent3d {width:side,height:side,depth_or_array_layers:1},
            ));
        });
        match result {
            Ok(scene) => {
                crate::diag::info(&format!("estandartes do End: {} de parede preparados com imagens locais",
                    scene.len()));
                self.city_banners=scene;
            }
            Err(error) => crate::diag::warn(&format!("estandartes do End: {error}")),
        }
    }

    /// Estado inativo de uma dimensão (cria novo se faltar, ex.: save
    /// antigo sem a dimensão final).
    fn inactive_mut(&mut self, dimension: Dimension) -> &mut DimensionState {
        if !self.inactive.iter().any(|state| state.dimension == dimension) {
            self.inactive.push(DimensionState::new(self.base_seed, dimension));
        }
        self.inactive
            .iter_mut()
            .find(|state| state.dimension == dimension)
            .expect("dimensão inativa garantida acima")
    }

    /// Troca a dimensão ativa com a inativa pedida (mundo, fornalhas,
    /// baús, mobs, drops, fluidos, redstone, tech, vila, endgame...).
    /// Jogador e inventário ficam.
    fn swap_to_dimension(&mut self, target: Dimension) {
        if self.shulker_session.is_some() { return; }
        if self.world.dimension == target {
            return;
        }
        // O endereço da sessão pertence à dimensão de origem, não
        // a uma eventual mesa legada nas mesmas coordenadas no destino.
        if self.enchant_open.is_some() || self.ender_chest_open.is_some() {
            self.close_ui();
        }
        self.furnace_clock.reset();
        self.bow_draw.cancel();
        self.eating.cancel();
        self.shield.cancel();
        self.detach_vehicle();
        self.stone_plates.release_where(&mut self.world,&mut self.redstone,|_,_|true);
        self.stone_plate_acc=0.0;
        let from = self.world.dimension;
        // Garante o destino e guarda o estado atual como inativo dele:
        // troca campo a campo com o estado do destino e renomeia esse
        // estado para a dimensão de onde viemos.
        self.inactive_mut(target);
        let index = self
            .inactive
            .iter()
            .position(|state| state.dimension == target)
            .expect("destino garantido");
        let inactive = &mut self.inactive[index];
        std::mem::swap(&mut self.world, &mut inactive.world);
        self.particles.clear();
        std::mem::swap(&mut self.furnaces, &mut inactive.furnaces);
        std::mem::swap(&mut self.chests, &mut inactive.chests);
        std::mem::swap(&mut self.enchanting, &mut inactive.enchanting);
        std::mem::swap(&mut self.anvils, &mut inactive.anvils);
        std::mem::swap(&mut self.brewing, &mut inactive.brewing);
        std::mem::swap(&mut self.mobs, &mut inactive.mobs);
        self.farm_active = self.mobs.iter().any(|m| m.breeding != crate::breeding::AnimalAge::Adult);
        std::mem::swap(&mut self.drops, &mut inactive.drops);
        std::mem::swap(&mut self.falling,&mut inactive.falling);
        std::mem::swap(&mut self.boats, &mut inactive.boats);
        std::mem::swap(&mut self.carts, &mut inactive.carts);
        std::mem::swap(&mut self.horses, &mut inactive.horses);
        std::mem::swap(&mut self.campfires, &mut inactive.campfires);
        std::mem::swap(&mut self.cod, &mut inactive.cod);
        std::mem::swap(&mut self.orbs, &mut inactive.orbs);
        std::mem::swap(&mut self.fluids, &mut inactive.fluids);
        std::mem::swap(&mut self.redstone, &mut inactive.redstone);
        std::mem::swap(&mut self.tech, &mut inactive.tech);
        std::mem::swap(&mut self.village, &mut inactive.village);
        std::mem::swap(&mut self.endgame, &mut inactive.endgame);
        std::mem::swap(&mut self.structures, &mut inactive.structures);
        std::mem::swap(&mut self.wither, &mut inactive.wither);
        std::mem::swap(&mut self.beacons, &mut inactive.beacons);
        std::mem::swap(&mut self.spawner, &mut inactive.spawner);
        inactive.dimension = from;
        self.flush_cart_detectors();
        // A dimensão carregada do save pode trazer o circuito por hidratar.
        // Rode o primeiro lote antes do primeiro movimento.
        let changed = self.redstone.tick_for_containers(&mut self.world,0.0,&self.furnaces,&self.chests,&self.items);
        self.refresh_piston_edits();
        for &pos in &changed {
            if self.world.get_block(pos) == crate::block::POWERED_RAIL_ON {
                self.carts.wake_powered_rail(pos);
            }
        }
        self.queue_affected_many(&changed);
        self.breaking.reset();
        self.close_ui();
        self.observe_qa_advancement(crate::advancement::Event::ChangedDimension{from,to:target});
    }

    /// Viagem pelo portal de obsidiana: destino na escala 8:1, acha o
    /// portal correspondente do outro lado ou constrói um 4x5 novo lá.
    fn travel_through_portal(&mut self) {
        if self.shulker_session.is_some() { return; }
        self.audio.play(Sound::Portal, 1.0);
        let from = self.world.dimension;
        let target_dimension = from.other();
        let target = travel_target(from, self.player.pos);
        let frame = {
            let inactive = self.inactive_mut(target_dimension);
            match find_existing_portal(&inactive.world, target, 32) {
                Some(frame) => frame,
                None => create_portal(&mut inactive.world, target),
            }
        };
        let arrival = frame.center();
        self.swap_to_dimension(target_dimension);
        self.swim_audio.reset();
        self.player.pos = arrival;
        self.player.vel = Vec3::ZERO;
        self.fall_peak_y = arrival.y;
        self.reset_streaming_around_player();
        println!(
            "Portal: {} -> {} em ({:.0}, {:.0}, {:.0})",
            from.name(),
            self.world.dimension.name(),
            arrival.x,
            arrival.y,
            arrival.z
        );
    }

    /// Viagem pelo portal final: principal -> ilha final (plataforma de
    /// chegada); portal de saída da final -> spawn do principal.
    fn travel_through_final_portal(&mut self) {
        if self.shulker_session.is_some() { return; }
        self.audio.play(Sound::Portal, 1.0);
        let from = self.world.dimension;
        match from {
            Dimension::Overworld => {
                self.swap_to_dimension(Dimension::Final);
                self.swim_audio.reset();
                self.player.pos = FINAL_ARRIVAL;
                self.player.vel = Vec3::ZERO;
                self.fall_peak_y = FINAL_ARRIVAL.y;
                self.reset_streaming_around_player();
                if self.endgame.ensure_boss() {
                    println!("Dimensao final: o dragao do vazio despertou. Quebre os cristais dos pilares para ele parar de curar.");
                } else if self.endgame.boss_defeated {
                    println!("Dimensao final: chefe ja derrotado; o portal de saida fica no centro da ilha.");
                } else {
                    println!("Dimensao final: o dragao do vazio continua vivo.");
                }
            }
            Dimension::Final => {
                self.swap_to_dimension(Dimension::Overworld);
                self.swim_audio.reset();
                self.player.pos = self.spawn;
                self.player.vel = Vec3::ZERO;
                self.fall_peak_y = self.spawn.y;
                self.reset_streaming_around_player();
                println!("Portal de saida: de volta ao mundo principal, no spawn.");
            }
            Dimension::Infernal => {}
        }
    }

    /// Isqueiro na mão mirando a moldura: acende o portal se houver
    /// moldura de obsidiana válida encostada no clique.
    fn use_flint_and_steel(&mut self, hit: crate::raycast::RayHit) -> bool {
        let creative_empty_hand =
            self.survival.mode.is_creative() && self.held_stack().is_none();
        if self.held_stack().map(|stack| stack.item) != Some(ITEM_FLINT_AND_STEEL)
            && !creative_empty_hand
        {
            return false;
        }
        // Isqueiro direto na TNT detona (armadilha/teste contido).
        if hit.id == crate::block::TNT {
            if self.survival.mode == GameMode::Survival {
                damage_held_tool(&mut self.survival, &self.items);
            }
            self.detonate_from(hit.block,self.survival.mode.is_creative());
            return true;
        }
        // Células candidatas: onde o bloco iria e os vizinhos do bloco
        // mirado (clicar na obsidiana por dentro da moldura).
        let mut candidates = vec![hit.place_pos()];
        for d in [
            IVec3::new(1, 0, 0),
            IVec3::new(-1, 0, 0),
            IVec3::new(0, 1, 0),
            IVec3::new(0, -1, 0),
            IVec3::new(0, 0, 1),
            IVec3::new(0, 0, -1),
        ] {
            candidates.push(hit.block + d);
        }
        for cell in candidates {
            if !self.world.get_block(cell).is_air() {
                continue;
            }
            if let Some(frame) = ignite_portal(&mut self.world, cell) {
                for portal_cell in frame.interior_cells() {
                    self.queue_affected(portal_cell);
                }
                if self.survival.mode == GameMode::Survival {
                    damage_held_tool(&mut self.survival, &self.items);
                }
                println!("Portal aceso! Entre e fique dentro para viajar.");
                return true;
            }
        }
        if creative_empty_hand {
            return false; // deixa colocar o bloco da paleta
        }
        println!("Isqueiro: nenhuma moldura de obsidiana valida aqui (minimo 4x5).");
        true
    }

    /// Drops de blocos destruídos por explosão: só com loot table
    /// vanilla convertida (`survives_explosion`/`explosion_decay`
    /// decidem); sem arquivo, explosão continua sem drop.
    fn explosion_drops(&mut self, destroyed: &[(IVec3, crate::block::BlockId)], radius: i32) {
        self.prune_item_frame_support();
        if self.survival.mode != GameMode::Survival {
            return;
        }
        for (pos, id) in destroyed {
            if self.shulker_session.is_some() && *id==crate::block::HOPPER {
                for stack in self.tech.kinetic.remove_block(*pos) {
                    self.drops.push(DroppedItem::from_block(stack,*pos));
                }
            }
            let def = *self.world.registry.get(*id);
            for stack in block_drops(
                *id,
                &def,
                *pos,
                None,
                &self.items,
                Some(radius as f32),
                false,
            ) {
                self.drops.push(DroppedItem::from_block(stack, *pos));
            }
        }
    }

    /// Explosão contida de TNT (armadilha do templo ou isqueiro):
    /// remove blocos quebráveis em raio pequeno (baú/bedrock ficam),
    /// remesha, avisa redstone/fluido e machuca por distância.
    fn detonate(&mut self,center:IVec3){
        self.detonate_from(center,false);
    }
    fn detonate_from(&mut self, center: IVec3, creative_attacker:bool) {
        self.play_at_block(Sound::Explosion, center);
        let center_pos=Vec3::new(center.x as f32+0.5,center.y as f32+0.5,center.z as f32+0.5);
        self.blast_item_frames(center_pos,7.0,creative_attacker);
        let (changed, destroyed) =
            crate::structures::explode_destroyed(&mut self.world, center, 3);
        self.frame_blast_chain(&destroyed,3,creative_attacker);
        // Suporte destruído por uma cadeia pode ter eliminado a
        // validação; remove o restante sem recontar os já explodidos.
        for f in self.world.prune_item_frames(None){self.frame_break_drops(f,creative_attacker);}
        self.explosion_drops(&destroyed, 3);
        for &(pos,id) in &destroyed {
            if crate::campfire::is_campfire(id) { self.drop_campfire_contents(pos); }
        }
        for pos in &changed {
            self.queue_affected(*pos);
            self.redstone.notify(*pos);
            self.fluids.notify(*pos);
            self.prune_ladder_support(*pos);
        }
        let center_pos = Vec3::new(
            center.x as f32 + 0.5,
            center.y as f32 + 0.5,
            center.z as f32 + 0.5,
        );
        let dist = (self.player.pos - center_pos).length();
        if dist < 7.0 && self.survival.mode == GameMode::Survival {
            let damage = (14.0 * (1.0 - dist / 7.0)).max(1.0);
            let (applied, _) = self.survival.damage_reduced(damage, &self.items);
            println!("Explosao! -{applied:.0} de vida ({:.0}/20)", self.survival.health);
        } else {
            println!("Explosao!");
        }
    }

    /// Salva no arquivo do mundo atual (`mundos/<slug>/mundo.dvxl`);
    /// sem mundo aberto (não deveria acontecer jogando) cai no
    /// `mundo.dvxl` antigo. Atualiza o meta (seed/modo) e a lista.

    /// Liga o cliente do ecossistema para o mundo que acabou de abrir/
    /// nascer, se a chave de desenvolvimento estiver ligada. Com a
    /// chave desligada só guarda o snapshot (para não apagar o estado
    /// ao salvar) e o jogo se comporta como a v9.
    fn eco_iniciar(&mut self, texto: Option<String>, versao_carregada: u32) {
        self.eco_texto = texto;
        self.eco_versao_carregada = versao_carregada;
        self.eco_projecao = Projecao::new();
        self.eco_timer = 0.0;
        self.eco_hora_anterior = self.day.time_of_day;
        if crate::ecossistema::chave_ligada() {
            let cliente = ClienteEco::novo(self.base_seed, self.eco_texto.as_deref());
            if let Some(erro) = &cliente.erro_carga {
                eprintln!(
                    "ecossistema: snapshot do save invalido ({erro}); comecando do zero neste mundo"
                );
            }
            if let Some(texto) = cliente.texto_save() {
                self.eco_texto = Some(texto.to_string());
            }
            println!(
                "ecossistema LIGADO (chave de desenvolvimento): populacao regional persistente, passo 1x/dia no trabalhador"
            );
            self.eco = Some(cliente);
            if let Some(eco) = &mut self.eco {
                eco.garantir_ao_redor(self.player.pos.x, self.player.pos.z);
            }
        } else {
            self.eco = None;
        }
    }

    /// Tick do ecossistema na thread principal: detecta a virada do
    /// dia (inclui dormir na cama), publica o passo para o trabalhador
    /// e, ~4x/s, consome instantâneos/eventos em lote e sincroniza a
    /// projeção visível. O passo em si nunca roda aqui.
    fn eco_tick(&mut self, dt: f32) {
        if self.eco.is_none() {
            self.eco_hora_anterior = self.day.time_of_day;
            return;
        }
        let hora = self.day.time_of_day;
        if hora < self.eco_hora_anterior - 0.5 {
            // Novo dia de jogo = um passo ecológico. Chuva/tempestade
            // acelera crescimento e repõe água (ambiente global).
            let ambiente = match self.weather.kind {
                WeatherKind::Clear => Ambiente::default(),
                WeatherKind::Rain => Ambiente {
                    growth: 1.06,
                    water: 1.10,
                },
                WeatherKind::Thunder => Ambiente {
                    growth: 1.08,
                    water: 1.12,
                },
            };
            if let Some(eco) = &self.eco {
                eco.passo_dia(ambiente);
            }
        }
        self.eco_hora_anterior = hora;
        self.eco_timer -= dt;
        if self.eco_timer > 0.0 {
            return;
        }
        self.eco_timer = 0.25;
        let (eventos, logs) = match &mut self.eco {
            Some(eco) => {
                eco.garantir_ao_redor(self.player.pos.x, self.player.pos.z);
                eco.poll()
            }
            None => return,
        };
        for log in logs {
            println!("{log}");
        }
        let snap = match self.eco.as_ref().and_then(|eco| eco.atual().cloned()) {
            Some(snap) => snap,
            None => return,
        };
        if let Some(eco) = &self.eco {
            if let Some(texto) = eco.texto_save() {
                self.eco_texto = Some(texto.to_string());
            }
        }
        self.eco_projecao.sincronizar(
            &snap,
            self.base_seed,
            &self.world,
            &mut self.mobs,
            self.player.pos,
            &eventos,
        );
    }


    /// Terreno do campo ambiental numa sonda: altitude/slope/cristas
    /// do worldgen (kernel macro), bioma 1:1, vale/água/dossel
    /// derivados. Barato: roda a 4 Hz no jogador e 1 Hz em 8 chunks.
    fn amb_terreno(&self, x: i32, z: i32, exposicao: crate::ambience::Exposicao) -> crate::ambience::Terreno {
        use crate::ambience::BiomaClima;
        use crate::biome::Biome;
        let seed = self.base_seed;
        let h = crate::generation::terrain_height(seed, x, z);
        let hx = crate::generation::terrain_height(seed, x + 64, z) - crate::generation::terrain_height(seed, x - 64, z);
        let hz = crate::generation::terrain_height(seed, x, z + 64) - crate::generation::terrain_height(seed, x, z - 64);
        let crista = |dx: i32, dz: i32| {
            (32..=128).step_by(32)
                .map(|d| crate::generation::terrain_height(seed, x + dx * d, z + dz * d) - h)
                .max().unwrap_or(0).max(0) as f32
        };
        let redor = (crate::generation::terrain_height(seed, x + 96, z)
            + crate::generation::terrain_height(seed, x - 96, z)
            + crate::generation::terrain_height(seed, x, z + 96)
            + crate::generation::terrain_height(seed, x, z - 96)) as f32 / 4.0;
        let biome = crate::biome::biome_at(seed, x, z);
        let bioma = match biome {
            Biome::Plains => BiomaClima::Plains,
            Biome::Forest | Biome::DarkForest => BiomaClima::Forest,
            Biome::Desert => BiomaClima::Desert,
            Biome::SnowyTaiga => BiomaClima::SnowyTaiga,
            Biome::Jungle => BiomaClima::Jungle,
            Biome::Savanna => BiomaClima::Savanna,
            Biome::Ocean => BiomaClima::Ocean,
            Biome::DeepOcean => BiomaClima::DeepOcean,
            Biome::Beach => BiomaClima::Beach,
            Biome::River => BiomaClima::River,
            Biome::Lake => BiomaClima::Lake,
            Biome::Mountains => BiomaClima::Mountains,
        };
        crate::ambience::Terreno {
            altitude: h as f32,
            bioma,
            inclinacao: [hx as f32 / 128.0, hz as f32 / 128.0],
            cristas: [crista(-1, 0), crista(1, 0), crista(0, -1), crista(0, 1)],
            dossel: match biome { Biome::Forest | Biome::DarkForest => 0.7, Biome::Jungle => 0.95, Biome::SnowyTaiga => 0.6, _ => 0.1 },
            agua: match biome { Biome::Ocean | Biome::DeepOcean => 1.0, Biome::River | Biome::Lake => 0.85, Biome::Beach => 0.5, _ => 0.05 },
            vale: ((redor - h as f32) / 28.0).clamp(0.0, 1.0),
            exposicao,
        }
    }

    /// Tick do campo ambiental (v11): relógio do mundo avança com o
    /// dia; a 4 Hz amostra o campo no jogador (frentes regionais
    /// determinísticas substituem o sorteio global), deriva o estado
    /// de clima que o resto do jogo consome, mede o abrigo por sondas
    /// e avança superfícies molhadas/neve dos chunks próximos.
    /// Invalidação imediata das âncoras de copa (revisões do dot
    /// na v14): a coleta é a 4 Hz, mas folha quebrada, ar abaixo
    /// tapado ou chunk descarregado não pode emitir até o próximo
    /// tick. Drena as mudanças do mundo e invalida só as entradas
    /// afetadas, sem segunda varredura. Estouro do registro
    /// descarta a lista inteira; a coleta do tick seguinte repovoa.
    /// Chamado no amb_tick E de novo após o update, antes de gerar
    /// as partículas do desenho: edição feita durante o update
    /// (quebrar/colocar bloco, fluido, mob) também mata a âncora
    /// no mesmo frame, não só no seguinte.
    fn amb_drenar_mudancas(&mut self) {
        let (mudancas, estourou) = self.world.drenar_mudancas();
        if estourou {
            self.amb_copas.clear();
        } else if !mudancas.is_empty() && !self.amb_copas.is_empty() {
            let mut edicoes: Vec<[i32; 3]> = Vec::new();
            let mut descarregados: Vec<[i32; 2]> = Vec::new();
            for mudanca in mudancas {
                match mudanca {
                    crate::world::MudancaMundo::Edicao(p) => edicoes.push([p.x, p.y, p.z]),
                    crate::world::MudancaMundo::ChunkDescarregado(c) => {
                        descarregados.push([c.x, c.z])
                    }
                }
            }
            crate::ambience::invalidar_copas(&mut self.amb_copas, &edicoes, &descarregados);
        }
    }

    fn amb_tick(&mut self, dt: f32) {
        self.amb_drenar_mudancas();
        if self.world.dimension != Dimension::Overworld {
            self.amb_copas.clear();
            return;
        }
        self.amb_ms = self.amb_ms.saturating_add((dt.min(0.1) * 1000.0) as u64);
        self.amb_timer -= dt;
        if self.amb_timer > 0.0 {
            return;
        }
        self.amb_timer = 0.25;
        let eye = self.player.eye();
        let (px, pz) = (eye.x.floor() as i32, eye.z.floor() as i32);
        // Sondas de abrigo: céu aberto acima e em 8 direções laterais
        // (luz do céu da célula, sem varrer coluna).
        let aberto = |x: i32, y: i32, z: i32| {
            (self.world.get_light(IVec3::new(x, y, z)).0 as f32 / 15.0).clamp(0.0, 1.0)
        };
        let ey = eye.y.floor() as i32;
        let acima = aberto(px, ey + 1, pz);
        let mut redor = [0.0f32; 8];
        for (i, (dx, dz)) in [(4,0),(-4,0),(0,4),(0,-4),(3,3),(3,-3),(-3,3),(-3,-3)].iter().enumerate() {
            redor[i] = aberto(px + dx, ey + 1, pz + dz);
        }
        self.amb_mistura = crate::ambience::mistura_abrigo(crate::ambience::SondasAbrigo { acima, redor: &redor });
        // Âncoras de copa conforme o contrato do PR #8: voxel
        // inteiro de folhas com AR imediatamente abaixo, só de
        // chunk carregado, varrido a 4 Hz e substituído por
        // inteiro a cada coleta; entre coletas, a invalidação por
        // edição/descarregamento no topo do amb_tick mata a âncora
        // no frame seguinte. Grade de 3 blocos,
        // raio 24, perto da altura do olho: voando alto sem copa
        // no alcance, a lista esvazia e a folha some do céu.
        self.amb_copas.clear();
        for dz in (-24..=24).step_by(3) {
            for dx in (-24..=24).step_by(3) {
                let (x, z) = (px + dx, pz + dz);
                if !self.world.contains_chunk(ChunkPos::from_world(x, z)) {
                    continue;
                }
                for y in (ey - 18..=ey + 18).rev() {
                    let id = self.world.get_block(IVec3::new(x, y, z));
                    if crate::block::is_leaves(id)
                        && self.world.get_block(IVec3::new(x, y - 1, z)).is_air()
                    {
                        self.amb_copas.push([x, y, z]);
                        break;
                    }
                }
            }
        }
        let exposicao = crate::ambience::Exposicao { ceu: acima, chuva: acima, vento: self.amb_mistura.vento };
        let campo = crate::ambience::Campo::novo(self.base_seed);
        let preparado = campo.preparar(eye.x, eye.z, self.amb_ms);
        let alvo = preparado.amostrar(eye.x, eye.z, self.amb_terreno(px, pz, exposicao));
        if let Some(env) = self.amb_suavizado.atualizar(self.amb_ms, alvo) {
            self.amb_env = env;
        }
        // Estado de clima derivado do campo (compatível com save e
        // com quem consome Weather: fogo, caldeirão, hostil, céu).
        let env = self.amb_env;
        let novo_kind = if env.tempestade > 0.42 && env.precipitacao > 0.18 {
            WeatherKind::Thunder
        } else if env.precipitacao > 0.16 {
            WeatherKind::Rain
        } else {
            WeatherKind::Clear
        };
        if novo_kind != self.weather.kind {
            self.weather.kind = novo_kind;
            match novo_kind {
                WeatherKind::Clear => println!("O tempo abriu."),
                WeatherKind::Rain => println!("Comecou a chover (frente regional; neve onde faz frio, deserto seco)."),
                WeatherKind::Thunder => println!("Tempestade com raios! Hostis podem aparecer de dia."),
            }
        }
        self.weather.intensity = (env.precipitacao * 1.6).clamp(0.0, 1.0);
        self.weather.remaining = 60.0;
        // Superfícies: 3x3 chunks ao redor, passo de 1 s ativo.
        let (cx, cz) = (px.div_euclid(16), pz.div_euclid(16));
        for dz in -1..=1 {
            for dx in -1..=1 {
                let chave = crate::ambience::ChaveChunk { x: cx + dx, z: cz + dz };
                let mut terrenos = [crate::ambience::Terreno::default(); crate::ambience::CELULAS];
                for (i, t) in terrenos.iter_mut().enumerate() {
                    if let Some([x, z]) = chave.centro_celula(i) {
                        let exp = crate::ambience::Exposicao {
                            ceu: aberto(x, self.world.surface_height(x, z) + 1, z),
                            chuva: aberto(x, self.world.surface_height(x, z) + 1, z),
                            vento: 1.0,
                        };
                        *t = self.amb_terreno(x, z, exp);
                    }
                }
                self.amb_superficies.atualizar(&preparado, chave, &terrenos, 1000);
            }
        }
    }

    fn save_game(&mut self) -> bool {
        self.save_game_with_new_city(None)
    }

    // O candidato é consumido uma vez, imediatamente após new_game.
    fn save_game_with_new_city(
        &mut self, new_city: Option<crate::end_city_scene::ship_progression::VerifiedShipPlan>,
    ) -> bool {
        // A grade e o cursor viram inventário ou drop antes do snapshot;
        // nenhum item é emprestado ao arquivo de um mundo carregado depois.
        self.close_ui();
        self.prune_item_frame_support();self.prune_sign_support(None);
        if !self.world.valid_sign_records()||self.inactive.iter().any(|d|!d.world.valid_sign_records()){
            self.show_error("NÃO DEU PARA SALVAR","Texto de placas inválido. O arquivo anterior foi mantido.".into(),ShellScreen::Paused);
            return false;
        }
        self.observe_qa_inventory_advancements(0.,true);
        self.observe_recipe_discovery();
        let archive_falling=|world:&mut World,state:&crate::falling_blocks::FallingRuntime| {
            state.saved_records(world).is_some_and(|rows|world.set_falling_records(&rows))
        };
        if !archive_falling(&mut self.world,&self.falling)
            || self.inactive.iter_mut().any(|dim|!archive_falling(&mut dim.world,&dim.falling))
        {
            self.show_error("NÃO DEU PARA SALVAR",
                "Ainda não foi possível salvar os blocos em queda. O save anterior foi mantido.".into(),
                ShellScreen::Paused);
            return false;
        }
        if let Err(error) = self.world.set_drop_records(&self.drops, &self.items)
            .and_then(|()| self.world.set_orb_records(&self.orbs))
            .and_then(|()| {
                for dim in &mut self.inactive {
                    dim.world.set_drop_records(&dim.drops, &self.items)?;
                    dim.world.set_orb_records(&dim.orbs)?;
                }
                Ok(())
            })
        {
            self.show_error(
                "NÃO DEU PARA SALVAR",
                format!("Itens e XP no chão: {error:?}. O arquivo anterior foi mantido."),
                ShellScreen::Paused,
            );
            return false;
        }
        let archive_vehicles = |world: &mut World,
                                boats: &crate::boat::BoatFleet,
                                carts: &crate::minecart::CartFleet,
                                horses: &crate::horse::HorseFleet| {
            world.set_boat_records(&boats.records().collect::<Vec<_>>()).is_ok()
                && world.set_cart_records(&carts.records().collect::<Vec<_>>())
                && world.set_horse_records(horses.records())
        };
        if !archive_vehicles(&mut self.world, &self.boats, &self.carts, &self.horses)
            || self.inactive.iter_mut().any(|dim|
                !archive_vehicles(&mut dim.world, &dim.boats, &dim.carts, &dim.horses))
        {
            self.show_error(
                "NÃO DEU PARA SALVAR",
                "Não foi possível gravar os barcos, carrinhos e cavalos. O arquivo anterior foi mantido.".into(),
                ShellScreen::Paused,
            );
            return false;
        }
        let archive_campfires = |world: &mut World, fires: &crate::campfire::Campfires| {
            world.set_campfire_records(&fires.records().collect::<Vec<_>>(),&self.items)
        };
        if !archive_campfires(&mut self.world,&self.campfires)
            || self.inactive.iter_mut().any(|dim| !archive_campfires(&mut dim.world,&dim.campfires))
        {
            self.show_error("NÃO DEU PARA SALVAR","Não foi possível gravar o conteúdo das fogueiras. O arquivo anterior foi mantido.".into(),ShellScreen::Paused);
            return false;
        }
        if !self.world.set_cod_records(&self.cod.archive())
            || self.inactive.iter_mut().any(|dim| !dim.world.set_cod_records(&dim.cod.archive()))
        {
            self.show_error("NÃO DEU PARA SALVAR","Não foi possível gravar os peixes. O arquivo anterior foi mantido.".into(),ShellScreen::Paused);
            return false;
        }
        if !self.world.set_squid_records(&crate::squid::snapshot(&self.mobs))
            ||self.inactive.iter_mut().any(|d|!d.world.set_squid_records(&crate::squid::snapshot(&d.mobs))){
            self.show_error("NÃO DEU PARA SALVAR","Não foi possível gravar lulas. O arquivo anterior foi mantido.".into(),ShellScreen::Paused);
            return false;
        }
        let now = self.farm_clock;
        let archive = |world: &mut World, mobs: &[Mob]| {
            world.set_farm_records(&crate::farm_save::snapshot(mobs, now))
        };
        if archive(&mut self.world, &self.mobs).is_err()
            || self.inactive.iter_mut().any(|dim| archive(&mut dim.world, &dim.mobs).is_err())
        {
            self.show_error(
                "NÃO DEU PARA SALVAR",
                "Não foi possível gravar o curral. O arquivo anterior foi mantido.".into(),
                ShellScreen::Paused,
            );
            return false;
        }
        let save_path = self
            .current_world
            .as_ref()
            .map(|entry| entry.save_path.clone())
            .unwrap_or_else(|| Path::new(SAVE_PATH).to_path_buf());
        let player = save::PlayerSave::new(
            self.player.pos,
            self.player.yaw,
            self.player.pitch,
            self.spawn,
            self.survival.clone(),
        );
        let extras = save::SaveExtras {
            furnaces: &self.furnaces,
            chests: &self.chests,
            button_timers: self.redstone.button_timers(),
            enchanting: &self.enchanting,
            anvils: &self.anvils,
            brewing: Some(&self.brewing),
            tech: Some(&self.tech),
            village: Some(save::VillageSave { state: &self.village, mobs: &self.mobs }),
            endgame: Some(&self.endgame),
            structures: Some(&self.structures),
            wither: self.wither.as_ref(),
            beacons: Some(&self.beacons),
        };
        let other_extras: Vec<save::SaveExtras> = self
            .inactive
            .iter()
            .map(|state| save::SaveExtras {
                furnaces: &state.furnaces,
                chests: &state.chests,
                button_timers: state.redstone.button_timers(),
                enchanting: &state.enchanting,
                anvils: &state.anvils,
                brewing: Some(&state.brewing),
                tech: Some(&state.tech),
                village: Some(save::VillageSave { state: &state.village, mobs: &state.mobs }),
                endgame: Some(&state.endgame),
                structures: Some(&state.structures),
                wither: state.wither.as_ref(),
                beacons: Some(&state.beacons),
            })
            .collect();
        let others: Vec<(&World, &save::SaveExtras)> = self
            .inactive
            .iter()
            .zip(other_extras.iter())
            .map(|(state, extras)| (&state.world, extras))
            .collect();
        // Ecossistema: texto mais recente do trabalhador (ou o
        // guardado do load, com a chave desligada — nunca apaga).
        if let Some(eco) = &mut self.eco {
            let _ = eco.poll();
            if let Some(texto) = eco.texto_save() {
                self.eco_texto = Some(texto.to_string());
            }
            // Primeira gravação v17 num mundo v16: backup do arquivo
            // anterior ao lado, como nas migrações anteriores.
            if self.eco_versao_carregada < save::SAVE_VERSION_ECO {
                match save::ensure_backup(&save_path) {
                    Ok(true) => println!(
                        "ecossistema: backup do save anterior em {}",
                        save::backup_path(&save_path).display()
                    ),
                    Ok(false) => {}
                    Err(e) => eprintln!("ecossistema: falha no backup do save: {e}"),
                }
                self.eco_versao_carregada = save::SAVE_VERSION_ECO;
            }
        }
        let mut native_profile = None;
        let result = if let Some(proof) = new_city {
            let Some(entry) = self.current_world.as_ref() else {
                self.show_error("NÃO DEU PARA SALVAR", "Pasta do mundo novo ausente.".into(), ShellScreen::Paused);
                return false;
            };
            // As dimensões ainda não visitadas foram preparadas vazias
            // por new_game. O leitor as repõe; todo save posterior mantém
            // as dimensões, conteúdo e alterações integralmente.
            save::game_to_bytes_with_discoveries(self.base_seed,&self.world,&player,&extras,
                &[],&self.weather,self.eco_texto.as_deref(),self.recipe_discovery.archived())
                .map_err(|e| e.to_string())
                .and_then(|bytes| save::end_city_profile::CityProfile::initialize_native(&entry.dir,&bytes,proof)
                    .map_err(|e| e.to_string()))
                .map(|profile| native_profile = Some(profile))
        } else if let Some(session)=&mut self.shulker_session {
            save::shulker_box_profile::collect_bindings(&player,
                std::iter::once((&self.world,&self.chests)).chain(self.inactive.iter().map(|s|(&s.world,&s.chests))))
                .and_then(|bindings| {
                    let inner = save::game_to_bytes_with_discoveries(self.base_seed,&self.world,&player,&extras,
                        &others,&self.weather,self.eco_texto.as_deref(),self.recipe_discovery.archived())?;
                    let hoppers=save::shulker_box_profile::collect_hopper_extensions(
                        std::iter::once((&self.world,&self.tech)).chain(self.inactive.iter().map(|s|(&s.world,&s.tech))))?;
                    session.write(&save_path,&inner,&bindings,&hoppers,&self.items)
                }).map_err(|e|e.to_string())
        } else if let Some(profile)=&self.city_profile {
            if !profile.matches_save_path(&save_path) {
                Err("A sessão da cidade só salva no próprio mundo.".into())
            } else {
                save::game_to_bytes_with_discoveries(self.base_seed,&self.world,&player,&extras,
                    &others,&self.weather,self.eco_texto.as_deref(),self.recipe_discovery.archived())
                    .map_err(|e|e.to_string())
                    .and_then(|bytes|profile.save(&bytes).map_err(|e|e.to_string()))
            }
        } else if let Some(timing) = &self.phantom_timing {
            save::game_to_bytes_with_discoveries(self.base_seed,&self.world,&player,&extras,
                &others,&self.weather,self.eco_texto.as_deref(),self.recipe_discovery.archived())
                .and_then(|base| timing.persist(&save_path, base, self.phantom_qa.as_deref(), self.day.time_of_day))
                .map_err(|e| e.to_string())
        } else if let Some(session)=&self.advancement_session {
            save::game_to_bytes_with_discoveries(self.base_seed,&self.world,&player,&extras,
                &others,&self.weather,self.eco_texto.as_deref(),self.recipe_discovery.archived())
                .and_then(|base|session.persist(&save_path,base))
                .map_err(|e| e.to_string())
        } else {
            save::save_game_with_discoveries(self.base_seed,&self.world,&player,&extras,
                &others,&self.weather,self.eco_texto.as_deref(),self.recipe_discovery.archived(),&save_path)
                .map_err(|e|e.to_string())
        };
        drop(others);
        drop(other_extras);
        match result {
            Ok(()) => {
                if let Some(profile) = native_profile {
                    // Liga antes do primeiro chunk do End. Nenhum mundo
                    // legado recebe o plano durante a troca de sessão.
                    let state = self.inactive_mut(Dimension::Final);
                    if let Err(e) = profile.bind_end_world(&mut state.world) {
                        self.show_error("REABRA O MUNDO CRIADO",
                            format!("O primeiro save está intacto: {e}"), ShellScreen::Worlds);
                        return false;
                    }
                    self.replace_city_profile(Some(profile));
                }
                println!("Mundo e jogador salvos em {}", save_path.display());
                if let Some(entry) = &mut self.current_world {
                    entry.seed = Some(self.base_seed);
                    entry.mode = Some(self.survival.mode.name().to_string());
                    let _ = crate::shell::write_world_meta(entry);
                }
                self.refresh_worlds();
                true
            }
            Err(e) => {
                self.show_error("NÃO DEU PARA SALVAR", format!("{e}"), ShellScreen::Paused);
                false
            }
        }
    }

    /// F9: recarrega o mundo atual do disco. Erro vira tela amigável
    /// e o arquivo fica intacto (nada é apagado nem sobrescrito).
    fn load_save(&mut self) {
        let path = self
            .current_world
            .as_ref()
            .map(|entry| entry.save_path.clone())
            .unwrap_or_else(|| Path::new(SAVE_PATH).to_path_buf());
        if let Err(message) = self.load_save_from(&path) {
            self.show_error(
                "NÃO DEU PARA CARREGAR",
                format!("{message} - o arquivo ficou intacto"),
                ShellScreen::Paused,
            );
            self.settings_from_pause = true;
        }
    }

    fn load_save_from(&mut self, path: &Path) -> Result<(), String> {
        let root=std::env::var_os(save::end_city_profile::QA_CITY_ROOT_ENV);
        let shulker_root=std::env::var_os(save::shulker_box_profile::QA_ROOT_ENV);
        let phantom_root=std::env::var_os(crate::phantom_arena::ROOT_ENV);
        let has_visual=self.gfx.as_ref().is_some_and(|g|g.phantom_tile.is_some());
        self.load_save_with_phantom_scope(path,root.as_deref().map(Path::new),
            shulker_root.as_deref().map(Path::new),phantom_root.as_deref().map(Path::new),has_visual)
    }

    #[cfg(test)]
    fn load_save_in_preview_scope(&mut self, path: &Path, root: Option<&Path>) -> Result<(), String> {
        self.load_save_in_preview_scopes(path,root,None)
    }

    #[cfg(test)]
    fn load_save_in_preview_scopes(&mut self, path:&Path, root:Option<&Path>, shulker:Option<&Path>)
        -> Result<(),String>
    {
        self.load_save_with_phantom_scope(path,root,shulker,None,false)
    }

    fn load_save_with_phantom_scope(&mut self, path:&Path, root:Option<&Path>, shulker:Option<&Path>,
        phantom_root:Option<&Path>, phantom_visual:bool)
        -> Result<(),String>
    {
        self.load_save_with_phantom_profile(path,root,shulker,phantom_root,phantom_visual,
            std::env::var_os(phantom_qa::NATURAL_ENV).is_some_and(|v| v == "1"))
    }

    fn load_save_with_phantom_profile(
        &mut self, path:&Path, root:Option<&Path>, shulker:Option<&Path>,
        phantom_root:Option<&Path>, phantom_visual:bool, natural:bool,
    ) -> Result<(),String> {
        self.bow_draw.cancel();
        self.eating.cancel();
        self.shield.cancel();
        let mut timing_session = None;
        let mut natural_encounter = None;
        let mut natural_day_fraction = None;
        let mut advancement_session=None;
        let loaded=if let Some(scoped)=phantom_root.filter(|p| self.phantom_timing_opt_in
            && crate::phantom_arena::is_clock_save(path,p))
        {
            if natural {
                if !phantom_visual {
                    return Err("A bancada natural precisa da textura local do phantom".into());
                }
                save::load_natural_phantom(path,scoped).map(|(game,state)| {
                    let surface = save::clock_trial_overworld(&game).expect("assinatura validada pelo leitor");
                    natural_day_fraction = Some(state.visual_day_fraction);
                    let (timing,encounter) = phantom_qa::TimingTrial::from_natural(scoped,surface.seed,state);
                    timing_session = Some(timing);
                    natural_encounter = encounter;
                    (None,None,game)
                }).map_err(|e| e.to_string())
            } else {
                save::load_clock_trial_timing(path,scoped).map(|(game,timing)| {
                    timing_session = Some(phantom_qa::TimingTrial::new(scoped, timing));
                    (None,None,game)
                }).map_err(|e| e.to_string())
            }
        } else if let Some(scoped)=shulker.filter(|root|save::shulker_box_profile::is_qa_save(path,root)) {
            save::shulker_box_profile::QaSession::open(scoped,path,&self.items)
                .map(|(session,game)|(None,Some(session),game)).map_err(|e|e.to_string())
        } else if root.is_some_and(|root|save::end_city_profile::is_qa_city_save(path,root)) {
            save::end_city_profile::CityProfile::open(path.parent().expect("diretório QA validado"))
                .map(|(profile,game)|(Some(profile),None,game)).map_err(|e|e.to_string())
        } else if let Some(scope)=self.advancement_scope.as_ref().filter(|root|crate::advancement_qa::is_qa_save(root,path)){
            crate::advancement_qa::Session::open(scope,path).map(|(session,game)|{
                advancement_session=Some(session);
                (None,None,game)
            }).map_err(|e|e.to_string())
        } else {
            match save::load_game(path) {
                Ok(game) => Ok((None,None,game)),
                Err(save::SaveError::UnsupportedVersion(save::end_city_profile::NATIVE_VERSION))
                    if path.file_name().and_then(|name| name.to_str())==Some(crate::shell::WORLD_SAVE_FILE) => {
                        let dir=path.parent().ok_or("pasta do mundo nativo ausente")?;
                        save::end_city_profile::CityProfile::open_native(dir)
                            .map(|(profile,game)|(Some(profile),None,game)).map_err(|e|e.to_string())
                    }
                Err(e) => Err(e.to_string()),
            }
        };
        match loaded {
            Ok((profile,shulker_session,mut loaded)) => {
                #[cfg(feature = "qa-cat-arena")]
                let cat_session = self.load_cat_qa(path, &loaded.world)?;
                let natural_session = natural_day_fraction.is_some();
                let phantom_encounter=if natural_session { natural_encounter } else if phantom_root.is_some_and(|root|crate::phantom_arena::is_arena_save(path,root)) {
                    phantom_qa::Encounter::from_arena(&loaded.world,phantom_visual)?
                } else {None};
                let phantom_clock_trial=if !natural_session && phantom_root.is_some_and(|root|crate::phantom_arena::is_clock_save(path,root)) {
                    if timing_session.is_some() && loaded.dimension != Dimension::Overworld {
                        // Valide também o sinal da bancada no Overworld
                        // inativo, mas não ative encontro na outra dimensão.
                        let surface=save::clock_trial_overworld(&loaded).ok_or("Bancada sem Overworld assinado")?;
                        let _=phantom_qa::ClockTrial::from_save(surface,phantom_visual)?;
                        None
                    } else {
                        phantom_qa::ClockTrial::from_save(&loaded.world,phantom_visual)?
                    }
                } else {None};
                let mut archived_falling=HashMap::new();
                for world in std::iter::once(&mut loaded.world).chain(loaded.others.iter_mut().map(|d|&mut d.world)) {
                    let records=world.take_falling_records();
                    let recovered=crate::falling_blocks::FallingRuntime::restore(&records)
                        .ok_or("Registros de queda inválidos; sessão anterior foi mantida")?;
                    archived_falling.insert(world.dimension,recovered);
                }
                // A tela em aberto pertence à sessão anterior, não ao
                // inventário do arquivo que acabou de ser validado.
                self.close_ui();
                self.farm_clock = 0;
                self.farm_acc = 0.0;
                self.base_seed = loaded.base_seed;
                // Um save guarda o ponto de renascer do jogador, que
                // pode ser uma cama. Refaça o spawn original uma vez
                // por abertura, com a mesma regra dos mundos novos.
                let (x, y, z) = crate::generation::find_dry_spawn(self.base_seed)
                    .unwrap_or_else(|| {
                        let (x, z) = crate::geography::find_spawn(self.base_seed);
                        (x, crate::generation::terrain_height(self.base_seed, x, z) + 1, z)
                    });
                self.world_spawn = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
                self.compass_frame.set(None);
                self.compass_time = 0.0;
                self.replace_city_profile(profile);
                self.shulker_session=shulker_session;
                self.advancement_session=advancement_session;
                self.advancement_toasts.clear();
                self.advancement_screen=None;
                self.shulker_box_open=None;
                self.hopper_qa_open=None;
                self.world = loaded.world;
                self.falling=archived_falling.remove(&self.world.dimension).unwrap_or_default();
                let restored = self.boats.restore(&self.world.take_boat_records());
                debug_assert!(restored, "o leitor de save já validou BOT1");
                let restored = self.carts.restore(&self.world.take_cart_records());
                debug_assert!(restored, "o leitor de save já validou CRT1");
                self.horses = crate::horse::HorseFleet::new(self.base_seed);
                let restored = self.horses.restore(&self.world.take_horse_records());
                debug_assert!(restored, "o leitor de save já validou HOR1");
                let restored = self.campfires.restore(&self.world.take_campfire_records(),&self.items);
                debug_assert!(restored, "o leitor de save já validou CFI1");
                let restored = self.cod.restore(&self.world.take_cod_records());
                debug_assert!(restored, "o leitor de save já validou COD1");
                self.player.seated = false;
                self.particles.clear();
                // Âncoras de copa são do mundo anterior: fora, sem
                // emitir uma folha sequer no save novo. A coleta a
                // 4 Hz repovoa a partir do mundo carregado.
                self.amb_copas.clear();
                // Inativas do save + as que faltarem nascem novas da
                // seed derivada (save antigo sem a dimensão final).
                self.inactive = loaded
                    .others
                    .into_iter()
                    .map(|other| {
                        let mut state =
                            DimensionState::new(loaded.base_seed, other.dimension);
                        state.world = other.world;
                        state.falling=archived_falling.remove(&state.world.dimension).unwrap_or_default();
                        state.drops = state.world.take_drop_records();
                        let restored = state.boats.restore(&state.world.take_boat_records());
                        debug_assert!(restored, "o leitor de save já validou BOT1");
                        let restored = state.carts.restore(&state.world.take_cart_records());
                        debug_assert!(restored, "o leitor de save já validou CRT1");
                        let restored = state.horses.restore(&state.world.take_horse_records());
                        debug_assert!(restored, "o leitor de save já validou HOR1");
                        let restored = state.campfires.restore(&state.world.take_campfire_records(),&self.items);
                        debug_assert!(restored, "o leitor de save já validou CFI1");
                        let restored = state.cod.restore(&state.world.take_cod_records());
                        debug_assert!(restored, "o leitor de save já validou COD1");
                        state.orbs = state.world.take_orb_records();
                        state.furnaces = other.furnaces;
                        state.world.restore_furnace_lights(&state.furnaces);
                        state.chests = other.chests;
                        state.enchanting = other.enchanting;
                        state.anvils = other.anvils;
                        state.brewing = other.brewing;
                        state.tech = other.tech;
                        state.village = other.village_state;
                        state.mobs = other.village_mobs;
                        crate::farm_save::restore(&mut state.mobs, &state.world.farm_records(), 0);
                        let ok=crate::squid::restore(&mut state.mobs,&state.world.take_squid_records());
                        debug_assert!(ok);
                        state.endgame = other.endgame;
                        state.structures = other.structures;
                        state.wither = other.wither;
                        state.beacons = other.beacons;
                        state.redstone.restore_button_timers(other.button_timers);
                        state.carts.refresh_loaded_detectors(&state.world);
                        state.redstone.apply_detector_contacts(&mut state.world, state.carts.take_detector_events());
                        for chunk in state.world.chunks() {
                            state.redstone.revalidate_detector_chunk(&state.world, chunk.pos);
                        }
                        state.redstone.revalidate_loaded_powered_rails(&state.world);
                        state
                    })
                    .collect();
                for dimension in Dimension::ALL {
                    if dimension != loaded.dimension
                        && !self.inactive.iter().any(|state| state.dimension == dimension)
                    {
                        let mut state=DimensionState::new(loaded.base_seed, dimension);
                        if dimension==Dimension::Final {
                            if let Some(profile)=&self.city_profile {
                                let bound=profile.bind_end_world(&mut state.world);
                                debug_assert!(bound.is_ok());
                            }
                        }
                        self.inactive.push(state);
                    }
                }
                self.furnaces = loaded.furnaces;
                self.world.restore_furnace_lights(&self.furnaces);
                self.furnace_clock.reset();
                self.chests = loaded.chests;
                self.enchanting = loaded.enchanting;
                self.anvils = loaded.anvils;
                self.brewing = loaded.brewing;
                self.drink = None;
                self.tech = loaded.tech;
                self.village = loaded.village_state;
                self.endgame = loaded.endgame;
                self.structures = loaded.structures;
                self.wither = loaded.wither;
                self.beacons = loaded.beacons;
                self.player.gliding = false;
                self.player.rocket_timer = 0.0;
                self.weather = loaded.weather;
                self.lightning_pos = None;
                self.fluids = FluidSystem::new();
                self.redstone = Redstone::new();
                self.stone_plates = crate::pressure_plate::StonePlates::default();
                self.stone_plate_acc = 0.0;
                self.redstone.restore_button_timers(loaded.button_timers);
                self.carts.refresh_loaded_detectors(&self.world);
                self.redstone.apply_detector_contacts(&mut self.world, self.carts.take_detector_events());
                for chunk in self.world.chunks() {
                    self.redstone.revalidate_detector_chunk(&self.world, chunk.pos);
                }
                self.redstone.revalidate_loaded_powered_rails(&self.world);
                // Drene o primeiro lote antes do primeiro movimento. O mapa
                // e as malhas serão reconstruídos após a abertura do save.
                if self.shulker_session.is_none() {
                    for pos in self.tick_scoped_redstone(0.0) {
                        if self.world.get_block(pos) == crate::block::POWERED_RAIL_ON {
                            self.carts.wake_powered_rail(pos);
                        }
                    }
                }
                // Aldeões/golem voltam do save; mob comum não persiste.
                self.nausea_camera = Default::default();
                self.mobs = loaded.village_mobs;
                crate::farm_save::restore(&mut self.mobs, &self.world.farm_records(), 0);
                let ok=crate::squid::restore(&mut self.mobs,&self.world.take_squid_records());debug_assert!(ok);
                self.farm_active = self.mobs.iter().any(|m| m.breeding != crate::breeding::AnimalAge::Adult);
                self.orbs = self.world.take_orb_records();
                if let Some(player) = loaded.player {
                    self.swim_audio.reset();
                    self.player.pos = player.pos;
                    self.player.yaw = player.yaw;
                    self.player.pitch = player.pitch;
                    self.player.vel = Vec3::ZERO;
                    // O pico só vale para a queda da sessão atual;
                    // reabrir um save não é cair do mundo anterior.
                    self.fall_peak_y = player.pos.y;
                    self.was_on_ground = false;
                    self.player.on_ground = false;
                    self.spawn = player.spawn;
                    self.survival = player.survival;
                    if self.survival.mode == GameMode::Survival {
                        self.player.flying = false;
                    }
                }
                self.drops = self.world.take_drop_records();
                self.refresh_piston_edits();
                self.breaking.reset();
                self.attack_cooldown = 0.0;
                self.frame_attack_locked=false;
                self.frame_support_timer=0.;
                self.eco_iniciar(loaded.ecossistema.clone(), loaded.versao);
                self.recipe_notice=None;
                self.recipe_discovery=crate::vanilla_data::recipe_discovery::DiscoverySession::new(
                    crate::vanilla_data::global(),&self.recipes,loaded.recipe_discovery);
                self.observe_recipe_discovery();
                // Chunks editados do save já estão no mundo; o prime ativa a
                // área do jogador sem regenerar por cima deles.
                self.reset_streaming_around_player();
                self.phantom_timing = timing_session;
                if let Some(phase) = natural_day_fraction {
                    self.day.time_of_day = phase;
                } else if phantom_encounter.is_some() || phantom_clock_trial.is_some() {
                    self.day.time_of_day=0.70;
                    self.weather=Weather::from_save(WeatherKind::Clear,300.,131);
                }
                #[cfg(feature = "qa-cat-arena")]
                {
                    if cat_session.is_some() {
                        self.day.time_of_day = 0.25;
                        self.weather = Weather::from_save(WeatherKind::Clear, 300., 131);
                    }
                    self.cat_qa = cat_session;
                }
                self.phantom_qa=phantom_encounter;
                self.phantom_clock_trial=phantom_clock_trial;
                if self.shulker_session.is_some() {
                    let changed=self.tick_scoped_redstone(0.0);
                    self.refresh_piston_edits();
                    self.queue_affected_many(&changed);
                }
                println!("Mundo carregado de {}", path.display());
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    fn tick_regular_furnaces(&mut self, dt: f32) {
        // Um único relógio para todas as fornalhas comuns. Fatias
        // exatas impedem que erros f32 acumulados com o FPS encurtem
        // a carga e tiram a varredura de fornos da maioria dos frames.
        let furnace_ticks = self.furnace_clock.advance(dt);
        if furnace_ticks > 0 {
            let simulated = furnace_ticks as f32 * FURNACE_STEP_SECS;
            let mut changed_flames = Vec::new();
            for (&pos,furnace) in &mut self.furnaces {
                let initial=furnace.inventory_slots();
                let kind = FurnaceKind::from_block(self.world.get_block(pos)).unwrap_or_default();
                let was_burning = furnace.is_burning();
                furnace.tick_for(kind, simulated, &self.items);
                if was_burning != furnace.is_burning() {
                    self.world.set_furnace_lit(pos, furnace.is_burning());
                    changed_flames.push(ChunkPos::from_world(pos.x, pos.z));
                }
                if initial!=furnace.inventory_slots() {
                    self.redstone.notify_furnace_inventory(&self.world,pos);
                }
            }
            changed_flames.sort_unstable_by_key(|cp| (cp.x, cp.z));
            changed_flames.dedup();
            for cp in changed_flames { self.queue_mesh(cp); }
        }
    }

    fn tick_survival_effects(&mut self, dt:f32) {
        let nausea_ticks=|st:&SurvivalState|st.effects.get(EffectKind::Nausea)
            .map_or(0,|e|(f64::from(e.remaining)*20.0-1e-4).ceil().max(0.0) as u32);
        let before=nausea_ticks(&self.survival);
        self.survival.tick(dt);
        let after=nausea_ticks(&self.survival);
        self.nausea_camera.advance_frame(dt,before,after);
    }

    fn world_projection(&self,aspect:f32,far:f32)->crate::math::Mat4 {
        let projection=perspective(self.settings.fov_deg.to_radians(),aspect,0.1,far);
        if self.in_title_background() {return projection;}
        self.nausea_camera.apply(projection,self.nausea_camera.interpolation(),
            self.survival.effects.has(EffectKind::Nausea),1.0)
    }

    fn update(&mut self, dt: f32) {
        // Avanços é tela de pausa do jogo solo. Não avançar fome, tempo
        // ou progressão enquanto o painel está aberto.
        if self.advancement_screen.is_some(){return;}
        if self.screen==ShellScreen::Playing&&!self.world.sign_texts().is_empty(){
            self.sign_support_timer+=dt;
            if self.sign_support_timer>=1.{
                self.sign_support_timer=0.;self.prune_sign_support(None);
            }
        }
        if self.screen==ShellScreen::Playing && !self.world.item_frames().is_empty() {
            self.frame_support_timer+=dt;
            if self.frame_support_timer>=1.0 {
                self.frame_support_timer=0.;
                self.prune_item_frame_support();
            }
        }
        if self.advancement_session.is_some() && self.screen==ShellScreen::Playing && !self.survival.is_dead() {
            self.observe_qa_advancement(crate::advancement::Event::Tick);
        }
        if self.track_phantom_rest && self.screen==ShellScreen::Playing && !self.survival.is_dead() {
            self.survival.phantom_rest.advance(dt);
        }
        if self.phantom_timing.is_some() {
            self.tick_phantom_timing_trial(dt);
        }
        if self.phantom_clock_trial.is_some() {
            self.tick_phantom_clock_trial(dt);
        }
        if self.screen==ShellScreen::Playing && self.phantom_qa.is_some() {
            self.tick_phantom_qa(dt);
        }
        if self.ender_chest_open.is_some_and(|pos| !self.ender_chest_accessible(pos)) {
            self.close_ui();
        }
        self.observe_recipe_discovery();
        if self.endgame.gateway_cooldown > 0.0 {
            let next = self.endgame.gateway_cooldown - dt;
            self.endgame.gateway_cooldown = if next > 1e-5 { next } else { 0.0 };
        }
        self.tick_fishing(dt);
        self.compass_time += f64::from(dt);
        if self.mouse_right && self.grabbed && !self.ui_open && !self.survival.is_dead() {
            self.bow_draw.advance(dt, &self.survival.inventory, self.survival.mode);
        } else {
            self.bow_draw.cancel();
        }
        self.tick_eating(dt);
        self.update_campfires(dt);
        self.update_cod(dt);
        let drawing_bow = self.bow_draw.is_drawing();
        if self.mouse_right && self.grabbed && !self.ui_open && !self.survival.is_dead() {
            self.shield.advance_hands(&self.survival, dt);
        } else {
            self.shield.cancel();
        }
        let using_held = drawing_bow || self.eating.is_active()
            || self.shield.is_active_in_hands(&self.survival);
        let (sy, cy) = self.player.yaw.sin_cos();
        let forward = Vec3::new(-sy, 0.0, -cy);
        let right = Vec3::new(cy, 0.0, -sy);
        let mut wish = Vec3::ZERO;
        if !self.ui_open {
            if self.keys.contains(&KeyCode::KeyW) {
                wish = wish + forward;
            }
            if self.keys.contains(&KeyCode::KeyS) {
                wish = wish - forward;
            }
            if self.keys.contains(&KeyCode::KeyD) {
                wish = wish + right;
            }
            if self.keys.contains(&KeyCode::KeyA) {
                wish = wish - right;
            }
        }
        let jump = !self.ui_open && !self.player.seated && self.keys.contains(&KeyCode::Space);
        // Shift = correr; Control = agachar (no chao anda devagar,
        // voando/nadando desce). Agachado nao corre junto.
        let sneak_key = !self.ui_open && sneak_pressed(self.mod_keys());
        let down = sneak_key;
        self.player.sneaking = sneak_key;
        self.player.sprinting = !self.ui_open
            && !using_held
            && !sneak_key
            && sprint_pressed(self.mod_keys())
            && wish != Vec3::ZERO
            && self.survival.can_sprint();
        // Élitros: pulo (aperto novo) no ar abre as asas; tirar os
        // élitros ou eles quebrarem fecha. Criativo voando não plana.
        let jump_pressed = jump && !self.jump_was_down;
        self.jump_was_down = jump;
        // Voo criativo estilo vanilla: toque duplo de espaço alterna
        // (janela generosa em keys.rs). O primeiro toque pula normal,
        // o segundo no ar liga o voo; dois toques novos desligam.
        // Só no criativo — sobrevivência/élitros intactos. A tecla F
        // continua como atalho alternativo.
        let mut toggled_flight = false;
        if jump_pressed && self.survival.mode.is_creative() && self.horses.ridden().is_none() {
            let now = self.start.elapsed().as_secs_f32();
            if self.jump_double_tap.press(now) {
                self.player.flying = !self.player.flying;
                self.player.vel.y = 0.0;
                self.player.gliding = false;
                self.player.rocket_timer = 0.0;
                self.fall_peak_y = self.player.pos.y;
                toggled_flight = true;
                println!(
                    "Voo {} (toque duplo de espaço alterna; espaço sobe, Control desce)",
                    if self.player.flying { "ligado" } else { "desligado" }
                );
            }
        }
        if self.player.gliding && !self.elytra_equipped_usable() {
            self.player.gliding = false;
            self.player.rocket_timer = 0.0;
        }
        if jump_pressed
            && !toggled_flight
            && self.horses.ridden().is_none()
            && !self.player.on_ground
            && !self.player.flying
            && !self.player.in_water
            && !self.player.gliding
            && self.player.vel.y <= 0.5
            && self.elytra_equipped_usable()
        {
            self.player.gliding = true;
            self.fall_peak_y = self.player.pos.y;
            println!("Elitros abertos: olhe para onde quer planar; foguete de papel no botao direito da empurrao.");
        }
        let before = self.player.pos;
        let was_flying = self.player.flying;
        let was_gliding = self.player.gliding;
        let pre_vel_y = self.player.vel.y;
        // Efeitos de poção no corpo: velocidade/lentidão e salto.
        self.player.speed_multiplier = self.survival.effects.speed_multiplier()
            * if using_held && !self.player.flying && !self.player.gliding { crate::bow::DRAW_MOVE_FACTOR } else { 1.0 };
        self.player.jump_bonus = self.survival.effects.jump_bonus();
        self.player.levitation_speed = self.survival.effects.amplifier(EffectKind::Levitation)
            .map_or(0., |amp| f32::from(amp)+1.);
        if self.player.levitation_speed > 0.0 { self.player.gliding=false; }
        let in_boat = self.update_boats(dt);
        let in_cart = self.update_carts(dt);
        self.flush_cart_detectors();
        self.close_invalid_horse_equipment();
        let on_horse = self.update_horses(dt);
        let ground_jump = !in_boat && !in_cart && !on_horse
            && self.player.update_with_jump_event(&self.world, wish, jump, down, dt);
        let moved = self.player.pos - before;
        if !in_boat && !in_cart && !on_horse && !self.player.seated && !self.player.flying
            && !self.survival.is_dead() {
            let paddling = !self.ui_open && (wish != Vec3::ZERO || jump || down);
            for event in self.swim_audio.advance(
                &self.world, self.player.pos, self.player.eye(), moved, paddling, dt
            ).into_iter().flatten() {
                let gain = match event {
                    Sound::WaterSplash => 0.52,
                    Sound::SwimStroke => 0.35,
                    _ => 0.42,
                };
                self.audio.play(event, gain);
            }
        } else {
            self.swim_audio.reset();
        }

        let horizontal = (moved.x * moved.x + moved.z * moved.z).sqrt();
        // Animação da mão/item + partículas (tetos do preset).
        let settings_now = self.config.settings();
        if self.particles.cap() != settings_now.particle_cap {
            self.particles.set_cap(settings_now.particle_cap);
            self.particles.set_density(match self.config.preset {
                GraphicsPreset::Leve => 0.5,
                GraphicsPreset::Bonito => 1.0,
                GraphicsPreset::Ultra => 1.5,
            });
        }
        let speed_h = if dt > 0.0 { horizontal / dt } else { 0.0 };
        self.viewmodel.update(dt, speed_h, self.player.on_ground);
        if self.survival.inventory.selected != self.prev_selected_slot {
            self.prev_selected_slot = self.survival.inventory.selected;
            self.viewmodel.trigger_equip();
        }
        if self.mouse_left && self.grabbed && !self.ui_open && !self.viewmodel.is_swinging() {
            self.viewmodel.trigger_swing();
        }
        // Poeira correndo/andando rápido no chão.
        self.particle_step_timer -= dt;
        if self.player.on_ground && speed_h > 3.2 && self.particle_step_timer <= 0.0 {
            self.particle_step_timer = 0.22;
            let below = IVec3::new(
                self.player.pos.x.floor() as i32,
                (self.player.pos.y - 0.5).floor() as i32,
                self.player.pos.z.floor() as i32,
            );
            let tile = self
                .world
                .registry
                .get(self.world.get_block(below))
                .face_tile(1);
            let dir = Vec3::new(moved.x, 0.0, moved.z).normalized();
            self.particles.burst_step(self.player.pos, tile, dir);
        }
        {
            let world = &self.world;
            self.particles.update_with_ground(dt, |pos| {
                let cell = IVec3::new(
                    pos.x.floor() as i32,
                    pos.y.floor() as i32,
                    pos.z.floor() as i32,
                );
                if world.is_solid(cell) {
                    Some(cell.y as f32 + 1.0)
                } else {
                    None
                }
            });
        }

        if !was_flying && !self.player.seated {
            if self.player.in_water || self.player.in_lava || self.player.on_ladder || was_gliding {
                // Conserva o custo existente fora da locomoção seca.
                if horizontal > 0.0 {
                    let per_block = if self.player.sprinting { 0.1 } else { 0.01 };
                    self.survival.add_exhaustion(horizontal * per_block);
                }
                if jump && self.was_on_ground && self.player.vel.y > 0.0 {
                    self.survival.add_exhaustion(0.05);
                }
            } else {
                self.survival.record_land_movement(
                    horizontal, self.player.sprinting, self.player.on_ground, ground_jump,
                );
            }
        }

        // Dano de queda: acompanha o pico desde que saiu do chão.
        // Água ou agarrar uma escada interrompe a queda.
        let water_cushions_fall = if !in_boat && !in_cart && !on_horse && !was_flying {
            self.player
                .water_cushions_fall(&self.world, self.fall_peak_y - self.player.pos.y)
        } else {
            self.player.in_water
        };
        if water_cushions_fall || self.player.on_ladder || self.player.levitation_speed > 0.0 {
            self.fall_peak_y = self.player.pos.y;
        }
        if self.player.on_ground {
            if !self.was_on_ground && !was_flying {
                let distance = self.fall_peak_y - self.player.pos.y;
                if distance > 0.8 {
                    self.viewmodel
                        .trigger_land((distance / 6.0).clamp(0.15, 1.0));
                    let below = IVec3::new(
                        self.player.pos.x.floor() as i32,
                        (self.player.pos.y - 0.5).floor() as i32,
                        self.player.pos.z.floor() as i32,
                    );
                    let tile = self
                        .world
                        .registry
                        .get(self.world.get_block(below))
                        .face_tile(1);
                    self.particles.burst_land(
                        self.player.pos,
                        tile,
                        (distance / 5.0).clamp(0.2, 1.0),
                    );
                }
                // Salto amortece a queda: -1 bloco efetivo por nível.
                let cushion = self
                    .survival
                    .effects
                    .amplifier(EffectKind::Leaping)
                    .map(|amp| amp as f32 + 1.0)
                    .unwrap_or(0.0);
                // Pouso planando é seguro; só mergulho rápido demais
                // machuca (pelo impacto, não pela altura do voo).
                let damage = if was_gliding {
                    if pre_vel_y < -12.0 { (-pre_vel_y - 12.0) * 0.5 } else { 0.0 }
                } else {
                    fall_damage((distance - cushion).max(0.0))
                };
                if damage > 0.0 {
                    println!("Queda de {distance:.1} blocos: -{damage:.0} de vida");
                    self.survival.damage(damage);
                }
            }
            self.fall_peak_y = self.player.pos.y;
        } else {
            self.fall_peak_y = self.fall_peak_y.max(self.player.pos.y);
        }
        self.was_on_ground = self.player.on_ground;
        // Durabilidade dos élitros: 1 por segundo planando (survival).
        if self.player.gliding && self.survival.mode == GameMode::Survival {
            self.elytra_wear_timer += dt;
            while self.elytra_wear_timer >= 1.0 {
                self.elytra_wear_timer -= 1.0;
                if let Some(stack) = self.survival.armor[1].as_mut().filter(|st| st.item == ITEM_ELYTRA) {
                    if let Some(durability) = stack.durability.as_mut() {
                        *durability = durability.saturating_sub(1);
                        if *durability <= 1 {
                            self.player.gliding = false;
                            self.player.rocket_timer = 0.0;
                            println!("Elitros gastos demais para planar (durabilidade 1).");
                        }
                    }
                }
            }
        } else {
            self.elytra_wear_timer = 0.0;
        }
        self.beacon_tick(dt);

        // Mobs: spawn por distância/luz e IA leve (orçamento em mobs.rs).
        // Fora do principal não há sol nem ciclo: elevação 0 sempre.
        let sun = if self.world.dimension != Dimension::Overworld {
            0.0
        } else {
            self.day.sun_elevation()
        };
        // Clima regional do campo ambiental (v11): frentes móveis
        // determinísticas; raio quando o núcleo de tempestade passa.
        self.amb_tick(dt);
        self.weather.flash = (self.weather.flash - dt * 3.5).max(0.0);
        if self.world.dimension == Dimension::Overworld
            && self.weather.kind == WeatherKind::Thunder
        {
            let t = self.start.elapsed().as_secs_f32();
            if (t * 0.37).fract() < dt * 0.12 * self.amb_env.tempestade {
                let angle = t * 2.39996;
                let dist = 24.0 + (t * 7.0).fract() * 36.0;
                self.lightning_pos = Some(Vec3::new(
                    self.player.pos.x + angle.cos() * dist,
                    self.player.pos.y,
                    self.player.pos.z + angle.sin() * dist,
                ));
                self.weather.flash = 1.0;
                // Trovão com atraso pela distância (v11): ~343 m/s
                // comprimido para caber no jogo; volume/pan idem.
                let gain = (1.2 - dist / 60.0).clamp(0.35, 1.0);
                self.audio.play_panned(Sound::Thunder, gain, angle.sin() * 0.7);
            }
        }
        // Tempestade escurece o dia: hostil nasce como se fosse noite.
        let spawn_sun = if self.weather.kind == WeatherKind::Thunder
            && self.world.dimension == Dimension::Overworld
        {
            sun * (1.0 - self.weather.intensity * 0.9)
        } else {
            sun
        };
        // A transição para a tela de morte acontece depois deste ponto
        // do frame. No Nether, um corpo já morto não ativa o gerador.
        if self.world.dimension != Dimension::Infernal || !self.survival.is_dead() {
            if let Some(mob) = self.spawner.tick_difficulty_passivos(&self.world, &self.mobs, self.player.pos, spawn_sun, dt, self.settings.difficulty.hostile_cap(), self.eco.is_none()) {
                self.mobs.push(mob);
            }
        }
        // Vila: materializa aldeões/golem/saque perto do jogador, uma
        // vez só por casa/baú (estado persiste no save). ~1x por segundo.
        self.village_timer -= dt;
        if self.village_timer <= 0.0 {
            self.village_timer = 1.0;
            let report = activate_villages_with_chest_events(
                self.base_seed,
                &self.world,
                &mut self.village,
                &mut self.mobs,
                &mut self.chests,
                self.player.pos,
                &self.items,
                |pos| self.redstone.notify_chest_inventory(&self.world, pos),
            );
            // Estruturas de bioma: saque do templo/navio entra uma vez.
            if self.world.dimension == Dimension::Overworld {
                activate_structures_with_chest_events(
                    self.base_seed,
                    &self.world,
                    &mut self.chests,
                    &mut self.structures,
                    &self.items,
                    self.player.pos.x,
                    self.player.pos.z,
                    |pos| self.redstone.notify_chest_inventory(&self.world, pos),
                );
            }
            // Baús de ilha externa (élitros): saque único perto do jogador.
            if self.world.dimension == Dimension::Final {
                let delivered = activate_outer_island_chests_with_chest_events(
                    Dimension::Final.seed_for(self.base_seed),
                    &self.world,
                    &mut self.chests,
                    &mut self.structures.delivered,
                    &self.items,
                    self.player.pos,
                    |pos| self.redstone.notify_chest_inventory(&self.world, pos),
                );
                if delivered > 0 {
                    println!("Bau de ilha externa por perto: dentro tem elitros e foguetes de papel.");
                }
            }
            if report.villagers_spawned > 0 || report.golems_spawned > 0 {
                println!(
                    "Vila por perto: {} aldeao(oes) e {} golem. Botao direito num aldeao abre o comercio (esmeralda e a moeda).",
                    report.villagers_spawned, report.golems_spawned
                );
            }
        }
        // Comércio aberto com aldeão que morreu/sumiu/foi longe: fecha.
        if let Some(villager_id) = self.trade_open {
            let valid = self
                .mobs
                .iter()
                .find(|m| m.id == villager_id)
                .map(|m| (m.pos - self.player.pos).length() < 8.0)
                .unwrap_or(false);
            if !valid {
                self.close_ui();
            }
        }
        let targetable = self.survival.mode == GameMode::Survival && !self.survival.is_dead();
        self.update_shulker_sentries(targetable,dt);
        // Olhar nos olhos do enderman agride (antes da IA andar).
        if targetable
            && aggro_endermen_by_look(
                &mut self.mobs,
                &self.world,
                self.player.eye(),
                self.player.look_dir(),
            ) > 0
        {
            println!("Enderman irritado: voce olhou nos olhos dele.");
        }
        let precipitating = self.world.dimension == Dimension::Overworld
            && self.weather.kind.is_precipitating()
            && self.weather.intensity > 0.35;
        self.farm_acc += dt.min(0.1);
        while self.farm_acc >= 0.05 {
            self.farm_acc -= 0.05;
            self.farm_clock = self.farm_clock.saturating_add(1);
            if !self.world.bees.bees.is_empty(){self.tick_bees_qa(targetable);}
            if self.farm_active {
                let particles = &mut self.particles;
                self.farm_active = crate::breeding::advance_with_births(
                    &mut self.mobs, &self.world, self.farm_clock, self.eco.is_none(),
                    |pos| { particles.burst_hearts(pos, crate::anim::HeartBurst::Birth); },
                );
            }
        }
        if self.settings.difficulty.hostile_cap() == 0 {
            self.mobs.retain(|mob| mob.kind != MobKind::Creeper);
        }
        let held_food = if self.survival.is_dead() {
            None
        } else {
            self.held_stack().filter(|s| s.count > 0).map(|s| s.item)
        };
        self.stone_plate_acc += dt.min(0.1);
        let plate_ticks = (self.stone_plate_acc / crate::pressure_plate::SAMPLE_SECS) as u64;
        self.stone_plate_acc -= plate_ticks as f32 * crate::pressure_plate::SAMPLE_SECS;
        let mut plate_contacts = HashSet::new();
        let active = |p: IVec3| self.streamer.is_active(ChunkPos::from_world(p.x,p.z));
        let mut outcome = update_mobs_weather_with_plate_probe(
            &mut self.mobs,
            &self.world,
            self.player.pos,
            targetable,
            sun,
            dt,
            precipitating,
            held_food,
            |mob| if plate_ticks>0 && active(mob.pos.block_pos()) {
                crate::pressure_plate::contacts(&self.world,mob.aabb(),|cell| {
                    if active(cell) { plate_contacts.insert(cell); }
                });
            },
        );
        for &center in &outcome.creeper_ignited {
            let (listener, right) = (self.player.eye(), self.right_vec());
            self.audio.play_at(Sound::CreeperFuse, listener, right, center);
        }
        for &(pos,glow) in &outcome.squid_ink{
            self.particles.burst_hit(pos,if glow{crate::texture::TILE_GLOW_INK_SAC}else{crate::texture::TILE_INK_SAC});
        }
        for &center in &outcome.creeper_explosions {
            self.creeper_blast(center);
        }
        if self.shield.is_blocking_in_hands(&self.survival) && !self.survival.is_dead() {
            outcome.filter_player_strikes(|hit| self.try_shield_block(
                hit.source - self.player.pos,
                self.hostile_damage(hit.damage),
            ));
        }
        if outcome.player_damage > 0.0 {
            let (applied, _) = self
                .survival
                .damage_reduced(self.hostile_damage(outcome.player_damage), &self.items);
            self.player.knockback = self.player.knockback + outcome.player_knockback;
            println!(
                "Zumbi bateu: -{applied:.0} de vida ({:.0}/20)",
                self.survival.health
            );
        }
        if outcome.player_wither_secs > 0.0 && targetable && self.hostile_damage(1.0) > 0.0 {
            self.survival.effects.apply_java_duration(EffectKind::Wither, 0, outcome.player_wither_secs);
            println!("Esqueleto wither: murcha aplicada!");
        }
        for morte in outcome.deaths {
            if let Some(eco_id) = morte.eco_id {
                if let Some(eco) = &self.eco {
                    eco.remover_animal(eco_id, EcoCause::Ambiente);
                }
                self.eco_projecao.esquecer(eco_id);
            }
            if !morte.juvenile {
                let ghost = (morte.sheared || morte.wool_color != crate::dye_palette::DyeColor::White).then(|| {
                    let mut mob = Mob::new(morte.kind, morte.pos, morte.id);
                    mob.burn_timer = 0.5;
                    mob.restore_sheared(morte.sheared);
                    mob.restore_wool_color(morte.wool_color);
                    mob
                });
                self.mob_loot(morte.kind, morte.pos, ghost, false);
            }
        }
        if self.eco.is_none() {
            for graze in outcome.wool_grazes {
                if let Some(pos) = crate::shearing::apply_graze(&mut self.mobs, &mut self.world, graze) {
                    self.queue_affected(pos);
                }
            }
        }
        // Bolas de fogo do blaze entram na lista de projéteis da dimensão.
        self.endgame.projectiles.extend(outcome.projectiles);
        // Golpes mob→mob (golem em hostil, zumbi em aldeão) e portas
        // que aldeão/golem pediu para abrir no caminho.
        for (eco_id, _kind, pos, stacks, xp) in
            apply_mob_hits(&mut self.mobs, &outcome.mob_hits, &self.items)
        {
            if let Some(eco_id) = eco_id {
                if let Some(eco) = &self.eco {
                    eco.remover_animal(eco_id, EcoCause::Ambiente);
                }
                self.eco_projecao.esquecer(eco_id);
            }
            for stack in stacks {
                self.drops.push(DroppedItem::new(
                    stack,
                    pos + Vec3::new(0.0, 0.5, 0.0),
                    Vec3::new(0.0, 2.0, 0.0),
                ));
            }
            self.orbs.extend(split_xp_orbs(xp, pos + Vec3::new(0.0, 0.5, 0.0)));
        }
        for egg in outcome.eggs_laid {
            if egg.is_live(&self.mobs) && self.world.is_resident(egg.pos.block_pos()) {
                let stack = ItemStack::new(&self.items, crate::item::ITEM_EGG, 1);
                self.drops.push(DroppedItem::new(
                    stack,
                    egg.pos + Vec3::new(0.0, 0.18, 0.0),
                    Vec3::new(0.0, 0.8, 0.0),
                ));
            }
        }
        for door in outcome.door_toggles {
            let id = self.world.get_block(door);
            if crate::block::door_info(id).map(|(_, open, _)| !open).unwrap_or(false)
                && toggle_door(&mut self.world, door).is_some()
            {
                self.queue_affected(door);
                self.queue_affected(IVec3::new(door.x, door.y + 1, door.z));
            }
        }

        // Chefe wither: voa atrás do alvo mais próximo entre jogador,
        // aldeão e golem; no pacífico paira sem atacar nem quebrar.
        if let Some(mut boss) = self.wither.take() {
            let peaceful = self.hostile_damage(1.0) <= 0.0;
            let mut candidates: Vec<WitherTarget> = Vec::new();
            if targetable && !peaceful {
                candidates.push(WitherTarget { pos: self.player.pos + Vec3::new(0.0, 0.9, 0.0), is_player: true });
            }
            if !peaceful {
                for mob in &self.mobs {
                    if matches!(mob.kind, MobKind::Villager | MobKind::Golem) {
                        candidates.push(WitherTarget {
                            pos: mob.pos + Vec3::new(0.0, mob.def().height * 0.5, 0.0),
                            is_player: false,
                        });
                    }
                }
            }
            let target = pick_target(boss.pos, &candidates);
            let outcome = update_wither(&mut boss, target, self.settings.difficulty, dt);
            let boss_pos = boss.pos;
            self.wither = Some(boss);
            if let Some(radius) = outcome.initial_blast_radius {
                if radius > 0 {
                    println!("O chefe wither terminou de carregar e explodiu!");
                }
                self.wither_explosion(boss_pos, radius, true);
            }
            if outcome.player_damage > 0.0 && targetable {
                let (applied, _) = self.survival.damage_reduced(
                    self.hostile_damage(outcome.player_damage),
                    &self.items,
                );
                self.player.knockback = self.player.knockback + outcome.player_knockback;
                if outcome.player_wither_secs > 0.0 {
                    self.survival.effects.apply_java_duration(EffectKind::Wither, 0, outcome.player_wither_secs);
                }
                println!("Chefe wither bateu: -{applied:.0} de vida e murcha ({:.0}/20)", self.survival.health);
            }
            if let Some(projectile) = outcome.projectile {
                self.endgame.projectiles.push(projectile);
            }
        }
        // Chefe da dimensão final: voo/cura/contato/tiro em lógica pura.
        if self.world.dimension == Dimension::Final {
            // Avança nuvens existentes antes de criar as deste quadro.
            let body = (targetable && self.settings.difficulty != crate::shell::Difficulty::Peaceful)
                .then(|| self.player.aabb());
            let magic = self.endgame.dragon_breath.tick_player(dt, body);
            if magic > 0.0 {
                self.survival.damage(magic);
                self.audio.play(Sound::Hurt, 0.55);
            }
            self.endgame.ensure_boss();
            if let Some(mut boss) = self.endgame.boss.take() {
                let healing_pulses = self.endgame.crystal_link.advance(
                    &boss, self.endgame.crystal_mask, self.base_seed, dt,
                    |pos| self.world.is_resident(pos) && self.world.get_block(pos) == crate::block::END_CRYSTAL,
                );
                let was_perched = boss.phase == crate::endgame::DragonPhase::Perched;
                let outcome = update_dragon(&mut boss, healing_pulses, self.player.pos, targetable, dt);
                if was_perched && boss.phase != crate::endgame::DragonPhase::Perched {
                    self.endgame.dragon_breath.stop_perched();
                }
                if let Some(from) = outcome.perched_breath {
                    let pos = from.block_pos();
                    let y = ((pos.y - 16)..=pos.y).rev()
                        .find(|&y| self.world.is_solid(IVec3::new(pos.x, y, pos.z)))
                        .map_or(from.y, |y| y as f32 + 1.0);
                    self.endgame.dragon_breath.emit(crate::breath::BreathSource::PerchedFlame,
                        Vec3::new(from.x, y, from.z));
                }
                if outcome.player_damage > 0.0 {
                    let (applied, _) = self.survival.damage_reduced(
                        self.hostile_damage(outcome.player_damage),
                        &self.items,
                    );
                    self.player.knockback = self.player.knockback + outcome.player_knockback;
                    println!("Dragao bateu: -{applied:.0} de vida ({:.0}/20)", self.survival.health);
                }
                if let Some(projectile) = outcome.projectile {
                    self.endgame.projectiles.push(projectile);
                }
                self.endgame.boss = Some(boss);
            }
        }
        // Projéteis da dimensão (blaze/dragão/olho/pérola).
        if !self.endgame.projectiles.is_empty() {
            let mut projectiles = std::mem::take(&mut self.endgame.projectiles);
            if projectiles.len() > 64 {
                projectiles.drain(..projectiles.len() - 64);
            }
            for mut projectile in projectiles {
                if projectile.kind == ProjectileKind::PlayerArrow {
                    use crate::bow::ArrowEvent;
                    match crate::bow::step_player_arrow_with_targets(
                        &mut projectile, &self.world, &self.mobs, self.endgame.boss.as_ref(),
                        &self.endgame.shulkers.guards, &self.endgame.shulkers.bolts, dt,
                    ) {
                        ArrowEvent::HitShulker {index,damage} => {
                            self.apply_shulker_player_hit(index, damage, true);
                        }
                        ArrowEvent::HitShulkerBolt {index} => {
                            if index<self.endgame.shulkers.bolts.len() { self.endgame.shulkers.bolts.swap_remove(index); }
                        }
                        ArrowEvent::Flying => self.endgame.projectiles.push(projectile),
                        ArrowEvent::HitItemFrame{frame}=>{
                            self.strike_item_frame(frame,projectile.creative_owner||self.survival.mode.is_creative());
                        }
                        ArrowEvent::HitBlock { recoverable } => {
                            if recoverable {
                                self.drops.push(DroppedItem::new(
                                    ItemStack::new(&self.items, crate::item::ITEM_ARROW, 1),
                                    projectile.pos, Vec3::ZERO,
                                ));
                            }
                        }
                        ArrowEvent::HitChorusFlower { pos, recoverable } => {
                            if self.world.get_block(pos) == crate::block::CHORUS_FLOWER {
                                let def=*self.world.registry.get(crate::block::CHORUS_FLOWER);
                                self.world.set_block(pos,crate::block::AIR);
                                self.particles.burst_break(pos,def.face_tile(0));
                                self.play_at_block(Sound::BlockBreak(material_for_block(crate::block::CHORUS_FLOWER)),pos);
                                for stack in block_drops(crate::block::CHORUS_FLOWER,&def,pos,None,&self.items,None,true) {
                                    self.drops.push(DroppedItem::from_block(stack,pos));
                                }
                                self.queue_affected(pos);
                                self.redstone.notify(pos);
                                self.fluids.notify(pos);
                                self.pop_unsupported(pos);
                            }
                            if recoverable {
                                let arrow=ItemStack::new(&self.items,crate::item::ITEM_ARROW,1);
                                self.drops.push(DroppedItem::new(arrow,projectile.pos,Vec3::ZERO));
                            }
                        }
                        ArrowEvent::HitCrystal { pos } => {
                            // Um segundo projétil no mesmo frame pode chegar
                            // depois da remoção feita pela primeira flecha.
                            if self.world.get_block(pos) == crate::block::END_CRYSTAL {
                                self.world.set_block(pos, crate::block::AIR);
                                self.particles.burst_break(pos, crate::texture::TILE_CRYSTAL);
                                self.play_at_block(Sound::BlockBreak(material_for_block(crate::block::END_CRYSTAL)), pos);
                                self.explode_crystal_from(pos,projectile.creative_owner||self.survival.mode.is_creative());
                                self.queue_affected(pos);
                                self.redstone.notify(pos);
                                self.fluids.notify(pos);
                                self.pop_unsupported(pos);
                            }
                        }
                        ArrowEvent::HitMob { index, damage } => {
                            let mob = &mut self.mobs[index];
                            let died = mob.hurt(damage, projectile.vel);
                            let (kind, pos) = (mob.kind, mob.pos);
                            let (listener, right) = (self.player.eye(), self.right_vec());
                            self.audio.play_at(Self::mob_voice(kind), listener, right, pos);
                            self.particles.burst_hit(projectile.pos, crate::texture::TILE_WOOL);
                            if died {
                                let mob = self.mobs.remove(index);
                                self.mob_loot(kind, pos, Some(mob), true);
                            }
                        }
                        ArrowEvent::HitDragon { damage } => {
                            if let Some(boss) = self.endgame.boss.as_mut() {
                                if boss.hurt(damage) {
                                    let pos = boss.pos;
                                    self.on_dragon_death(pos);
                                }
                            }
                        }
                        ArrowEvent::Expired => {}
                    }
                    continue;
                }
                // Arremessável também quebra ao bater num mob.
                if projectile.kind == ProjectileKind::SplashPotion && projectile.age > 0.15 {
                    let hit_mob = self.mobs.iter().any(|mob| {
                        let center = mob.pos + Vec3::new(0.0, mob.def().height * 0.5, 0.0);
                        (center - projectile.pos).length() < 0.9 + mob.def().half_width
                    });
                    if hit_mob {
                        if let Some(item) = projectile.item {
                            self.splash_impact(projectile.pos, item);
                        }
                        continue;
                    }
                }
                // Crânio do wither também acerta aldeão/golem (alvos dele).
                if projectile.kind == ProjectileKind::WitherSkull && projectile.age > 0.15 {
                    let hit_index = self.mobs.iter().position(|mob| {
                        matches!(mob.kind, MobKind::Villager | MobKind::Golem) && {
                            let center = mob.pos + Vec3::new(0.0, mob.def().height * 0.5, 0.0);
                            (center - projectile.pos).length() < 0.9 + mob.def().half_width
                        }
                    });
                    if let Some(index) = hit_index {
                        let dir = Vec3::new(projectile.vel.x, 0.0, projectile.vel.z);
                        self.mobs[index].effects.apply_java_duration(EffectKind::Wither, 0, WITHER_EFFECT_SECS);
                        if self.mobs[index].hurt(projectile.damage, dir) {
                            let mob = self.mobs.remove(index);
                            let (kind, pos) = (mob.kind, mob.pos);
                            self.mob_loot(kind, pos, Some(mob), false);
                        }
                        let radius = wither_blast_radius(self.settings.difficulty, false);
                        self.wither_explosion(projectile.pos, radius, true);
                        continue;
                    }
                }
                let before=projectile.pos;
                let event = step_projectile(
                    &mut projectile,
                    &self.world,
                    self.player.pos,
                    targetable,
                    dt,
                );
                if projectile.kind==ProjectileKind::Egg && event!=ProjectileEvent::Expired {
                    let target=crate::eggs::struck_mob(&self.mobs,&self.world,before,projectile.pos);
                    if let Some(i)=target {
                        self.mobs[i].vel=self.mobs[i].vel+(projectile.vel*0.08);
                    }
                    if target.is_none(){
                        if let ProjectileEvent::HitItemFrame(frame)=event{
                            self.strike_item_frame(frame,projectile.creative_owner||self.survival.mode.is_creative());
                        }
                    }
                    if target.is_some() || matches!(event,ProjectileEvent::HitBlock|ProjectileEvent::HitItemFrame(_)) {
                        if self.eco.is_none() {
                            self.farm_active |= crate::eggs::hatch(
                                &mut self.mobs,&self.world,projectile.pos,projectile.egg_roll,self.farm_clock
                            )>0;
                        }
                        continue;
                    }
                }
                match (projectile.kind, event) {
                    (ProjectileKind::SkeletonArrow|ProjectileKind::BlazeFireball,ProjectileEvent::HitItemFrame(frame))=>{
                        self.strike_item_frame(frame,false);
                    }
                    (ProjectileKind::GhastFireball,ProjectileEvent::HitItemFrame(_))=>{
                        self.blast_item_frames(projectile.pos,2.,false);
                    }
                    (ProjectileKind::WitherSkull,ProjectileEvent::HitItemFrame(frame))=>{
                        let radius=wither_blast_radius(self.settings.difficulty,false);
                        if radius>0{self.wither_explosion(projectile.pos,radius,true);}
                        else {self.strike_item_frame(frame,false);}
                    }
                    (_, ProjectileEvent::Flying) => self.endgame.projectiles.push(projectile),
                    (ProjectileKind::WitherSkull, ProjectileEvent::HitPlayer) => {
                        let (applied, _) = self.survival.damage_reduced(
                            self.hostile_damage(projectile.damage),
                            &self.items,
                        );
                        let dir = Vec3::new(projectile.vel.x, 0.0, projectile.vel.z).normalized();
                        self.player.knockback =
                            self.player.knockback + dir * 6.0 + Vec3::new(0.0, 2.5, 0.0);
                        if self.hostile_damage(1.0) > 0.0 {
                            self.survival.effects.apply_java_duration(EffectKind::Wither, 0, WITHER_EFFECT_SECS);
                        }
                        println!("Cranio do wither: -{applied:.0} de vida e murcha ({:.0}/20)", self.survival.health);
                        let radius = wither_blast_radius(self.settings.difficulty, false);
                        self.wither_explosion(projectile.pos, radius, false);
                    }
                    (ProjectileKind::WitherSkull, ProjectileEvent::HitBlock) => {
                        let radius = wither_blast_radius(self.settings.difficulty, false);
                        self.wither_explosion(projectile.pos, radius, true);
                    }
                    (ProjectileKind::DragonFireball, ProjectileEvent::HitPlayer | ProjectileEvent::HitBlock | ProjectileEvent::HitItemFrame(_)) => {
                        if self.world.dimension == Dimension::Final {
                            let delta = self.player.pos - projectile.pos;
                            let pos = if targetable && delta.dot(delta) < 16.0 {
                                self.player.pos
                            } else {
                                // A amostra de colisão já pode estar dentro da parede.
                                projectile.pos - projectile.vel.normalized() * 0.26
                            };
                            self.endgame.dragon_breath.emit(crate::breath::BreathSource::Fireball, pos);
                        }
                    }
                    (ProjectileKind::BlazeFireball | ProjectileKind::GhastFireball, ProjectileEvent::HitPlayer) => {
                        let (applied, _) = self.survival.damage_reduced(
                            self.hostile_damage(projectile.damage),
                            &self.items,
                        );
                        let dir = Vec3::new(projectile.vel.x, 0.0, projectile.vel.z).normalized();
                        self.player.knockback =
                            self.player.knockback + dir * 6.0 + Vec3::new(0.0, 2.5, 0.0);
                        println!("Bola de fogo: -{applied:.0} de vida ({:.0}/20)", self.survival.health);
                    }
                    (ProjectileKind::SkeletonArrow, ProjectileEvent::HitPlayer) => {
                        if self.try_shield_block(projectile.vel * -1.0, self.hostile_damage(projectile.damage)) {
                            if projectile.deflect_skeleton_arrow() {
                                self.endgame.projectiles.push(projectile);
                            }
                            continue;
                        }
                        let (applied, _) = self.survival.damage_reduced(
                            self.hostile_damage(projectile.damage), &self.items,
                        );
                        if applied > 0.0 {
                            let dir = Vec3::new(projectile.vel.x,0.0,projectile.vel.z).normalized();
                            self.player.knockback = self.player.knockback + dir * 1.8;
                            self.audio.play(Sound::Hurt, 0.55);
                        }
                    }
                    (ProjectileKind::SplashPotion, _) => {
                        if let Some(item) = projectile.item {
                            self.splash_impact(projectile.pos, item);
                        }
                    }
                    (ProjectileKind::Eye, _) => {
                        // Olho cai como item de volta (sem quebrar nesta
                        // fase contida: localizar não consome o olho).
                        let stack = ItemStack::new(&self.items, ITEM_EYE_OF_ENDER, 1);
                        self.drops.push(DroppedItem::new(
                            stack,
                            projectile.pos,
                            Vec3::new(0.0, 1.0, 0.0),
                        ));
                    }
                    (ProjectileKind::Pearl, ProjectileEvent::HitGateway(at)) => {
                        self.try_end_gateway(at);
                    }
                    (ProjectileKind::Pearl, event) => {
                        if let ProjectileEvent::HitItemFrame(frame)=event{
                            self.strike_item_frame(frame,projectile.creative_owner||self.survival.mode.is_creative());
                        }
                        if projectile.pos.y > 1.0 {
                            self.swim_audio.reset();
                            self.player.pos = projectile.pos;
                            self.player.vel = Vec3::ZERO;
                            self.fall_peak_y = projectile.pos.y;
                            if self.survival.mode == GameMode::Survival {
                                self.survival.damage(2.0);
                            }
                            println!("Perola do vazio: teleportou.");
                        }
                    }
                    _ => {}
                }
            }
        }
        // Vazio abaixo da ilha final (e de qualquer mundo): dano contínuo
        // no survival; criativo volta para a chegada/spawn.
        if self.player.pos.y < -8.0 {
            if self.survival.mode.is_creative() {
                self.swim_audio.reset();
                self.player.pos = if self.world.dimension == Dimension::Final {
                    FINAL_ARRIVAL
                } else {
                    self.spawn
                };
                self.player.vel = Vec3::ZERO;
                self.fall_peak_y = self.player.pos.y;
            } else {
                self.survival.damage(8.0 * dt.min(0.1));
            }
        }

        // Ambiente: lava/fogo queimam, água e chuva apagam, submerso
        // gasta ar, cacto espeta.
        let player_block = self.player.pos.block_pos();
        let player_biome = self.player_column.biome(
            self.base_seed,
            player_block.x,
            player_block.z,
        );
        let raining_on_player = self.world.dimension == Dimension::Overworld
            && self.weather.raining_at(player_biome)
            && exposed_to_sky(&self.world, self.player.eye().block_pos());
        let touching_cactus = !self.survival.mode.is_creative()
            && !self.survival.is_dead()
            && self.player.touches_cactus(&self.world);
        self.survival.tick_environment_rain(
            dt.min(0.1),
            self.player.in_water,
            self.player.head_in_water,
            self.player.in_lava,
            raining_on_player,
            touching_cactus,
            &self.items,
        );
        self.survival.tick_suffocation(&self.world, &self.player, dt);
        self.survival.tick_campfire_contact(&self.world, self.player.aabb(), dt, &self.items);
        if plate_ticks > 0 {
            let active = |p: IVec3| self.streamer.is_active(ChunkPos::from_world(p.x,p.z));
            if !self.survival.is_dead() && active(self.player.pos.block_pos()) {
                crate::pressure_plate::contacts(&self.world,self.player.aabb(),|cell| {
                    if active(cell) { plate_contacts.insert(cell); }
                });
            }
            let changed = self.stone_plates.step(&mut self.world,&mut self.redstone,
                plate_contacts,active,plate_ticks);
            self.queue_affected_many(&changed);
        }
        // Placa de pressão pisada: detona a TNT logo abaixo (armadilha
        // do templo) com explosão contida e dano por distância.
        if self.world.get_block(player_block) == crate::block::PRESSURE_PLATE {
            let below = IVec3::new(player_block.x, player_block.y - 1, player_block.z);
            let under = IVec3::new(player_block.x, player_block.y - 2, player_block.z);
            let tnt = if self.world.get_block(below) == crate::block::TNT {
                Some(below)
            } else if self.world.get_block(under) == crate::block::TNT {
                Some(under)
            } else {
                None
            };
            if let Some(center) = tnt {
                self.detonate(center);
            }
        }
        // Chuva enche caldeirão exposto perto do jogador (varredura
        // pequena 1x por segundo, orçamento fixo).
        self.cauldron_timer -= dt;
        if self.cauldron_timer <= 0.0 {
            self.cauldron_timer = 1.0;
            if self.world.dimension == Dimension::Overworld
                && self.weather.kind.is_precipitating()
            {
                let center = player_block;
                for dz in -8..=8 {
                    for dx in -8..=8 {
                        for dy in -4..=4 {
                            let pos = IVec3::new(center.x + dx, center.y + dy, center.z + dz);
                            if !crate::block::cauldron_level(self.world.get_block(pos))
                                .is_some_and(|level| level < 3)
                            {
                                continue;
                            }
                            let biome = crate::biome::biome_at(self.base_seed, pos.x, pos.z);
                            if self.weather.raining_at(biome)
                                && rain_fill_cauldron(&mut self.world, pos, true)
                            {
                                self.queue_affected(pos);
                            }
                        }
                    }
                }
            }
        }
        self.tick_survival_effects(dt);
        if self.survival.is_dead() {
            // Tela de morte: drops/XP caem, mundo para, ele decide
            // renascer ou salvar e sair (shell_ui::on_player_death).
            self.on_player_death();
            return;
        }

        self.break_tick(dt);
        // Colocar repetindo enquanto segura o botão direito.
        if self.mouse_right && self.grabbed && !self.ui_open && !using_held {
            self.place_timer -= dt;
            if self.place_timer <= 0.0 {
                self.place_timer = 0.25;
                self.use_right(false);
            }
        } else {
            self.place_timer = 0.0;
        }

        self.expire_shulker_drops(dt);
        update_drops(
            &mut self.drops,
            &self.world,
            self.player.pos,
            &mut self.survival.inventory,
            &self.items,
            dt,
        );
        self.observe_qa_inventory_advancements(dt,false);
        // Orbes de XP coletados somam pontos (e nível).
        let xp_gained = update_xp_orbs(&mut self.orbs, &self.world, self.player.pos, dt);
        if xp_gained > 0 {
            self.audio.play(Sound::Xp, 0.65);
            let levels = self.survival.experience.add(xp_gained);
            if levels > 0 {
                self.audio.play(Sound::LevelUp, 0.9);
                println!("Nível {}!", self.survival.experience.level);
            }
        }
        self.tick_regular_furnaces(dt);
        // Suportes preparam mesmo com a tela fechada (20 s por passo).
        let mut brewed = 0;
        for state in self.brewing.values_mut() {
            if state.tick(dt.min(0.1)) {
                brewed += 1;
            }
        }
        if brewed > 0 {
            self.audio.play(Sound::UiClick, 0.8);
            println!("Suporte de pocoes: preparo pronto ({brewed}).");
        }
        self.drink_tick(dt.min(0.1));
        // Tech unificada: rede localizada com orçamento por tick;
        // fluido que o conduíte colocou/tirou pede remesh e aviso.
        {
            let mut tech = std::mem::replace(&mut self.tech, TechState::new());
            let report = if let Some(session)=&mut self.shulker_session {
                tech.tick_shulker_qa(&self.world,&mut self.chests,&mut session.boxes,dt.min(0.1),&self.items,
                    |cp|self.streamer.is_active(cp))
            } else {
                tech.tick(&mut self.world,&mut self.chests,&mut self.furnaces,dt.min(0.1),&self.items)
            };
            self.tech = tech;
            let mut dirty=report.changed_inventories;
            dirty.sort_unstable_by_key(|p|(p.x,p.y,p.z));
            dirty.dedup();
            for pos in dirty { self.redstone.notify_chest_inventory(&self.world,pos); }
            for pos in report.changed_blocks {
                self.queue_affected(pos);
                self.redstone.notify(pos);
                self.fluids.notify(pos);
            }
            if report.fuses_burned > 0 {
                println!(
                    "Sobrecarga: {} fusivel(is) queimado(s). Maquina de tier baixo em voltagem alta recusa energia (sem explosao); troque com fio de cobre.",
                    report.fuses_burned
                );
            }
        }
        // Redstone: fila localizada com orçamento; bloco que mudou
        // (fio, lâmpada, pistão) pede remesh do chunk afetado.
        {
            let changed = self.tick_scoped_redstone(dt.min(0.1));
            self.refresh_piston_edits();
            for &pos in &changed {
                if self.world.get_block(pos) == crate::block::POWERED_RAIL_ON {
                    self.carts.wake_powered_rail(pos);
                }
            }
            for &pos in &changed {
                self.prune_ladder_support(pos);
            }
            self.queue_affected_many(&changed);
        }
        self.tick_falling(dt);
        // Fluidos: fila com orçamento; célula que mudou pede remesh,
        // avisa redstone e pode derrubar planta sem apoio.
        {
            let mut fluids = std::mem::replace(&mut self.fluids, FluidSystem::new());
            let changed = fluids.tick(&mut self.world, dt.min(0.1));
            // Planta quebrada pela água dropa pelo loot existente.
            let broken_plants = fluids.take_broken_plants();
            self.fluids = fluids;
            if self.survival.mode == GameMode::Survival {
                for (pos, id) in broken_plants {
                    let def = *self.world.registry.get(id);
                    for stack in block_drops(id, &def, pos, None, &self.items, None, false) {
                        self.drops.push(DroppedItem::from_block(stack, pos));
                    }
                }
            }
            for pos in changed {
                self.queue_affected(pos);
                self.redstone.notify(pos);
                self.pop_unsupported(pos);
            }
            // Relight do fluido fora do tick, com orçamento por
            // frame: chunk que terminou pede remesh com a luz nova.
            // Roda todo frame (não só com mudança) para o backlog
            // drenar entre um espalhamento e outro.
            let center = ChunkPos::from_world(
                self.player.pos.x.floor() as i32,
                self.player.pos.z.floor() as i32,
            );
            let mut fluids = std::mem::replace(&mut self.fluids, FluidSystem::new());
            let relit = if self.relight_legacy_mesh {
                fluids.process_light_legacy_mesh(&mut self.world, Some(center))
            } else {
                fluids.process_light(&mut self.world, Some(center))
            };
            self.fluids = fluids;
            if let Some(probe) = &mut self.snapshot_probe {
                probe.records_relight(relit.len());
            }
            for pos in relit {
                self.queue_chunk_and_neighbors(pos);
            }
        }
        // Agricultura: random tick ao redor do jogador (principal e infernal,
        // onde a verruga cresce na areia de almas).
        self.farm_timer += dt;
        if self.farm_timer >= 0.2 && self.world.dimension != Dimension::Final {
            self.farm_timer = 0.0;
            let center = self.player.pos.block_pos();
            let changed = random_tick(&mut self.world, center, 128, &mut self.farm_rng);
            self.queue_affected_many(&changed);
        }
        if self.world.dimension == Dimension::Overworld {
            self.day.advance(dt.min(0.1));
            self.eco_tick(dt);
        }

        // --- Áudio procedural: passos, chuva, ambiente, mobs,
        // máquinas, chefe e dano. Tudo espaçado e com teto de vozes
        // no mixer; sem dispositivo é silêncio sem custo relevante.
        self.audio.update(dt);
        if self.survival.health < self.audio_prev_health - 0.01
            && !self.survival.is_dead()
        {
            self.audio.play(Sound::Hurt, 0.9);
        }
        self.audio_prev_health = self.survival.health;
        if self.player.on_ground && !was_flying && !self.player.in_water {
            self.audio_step_acc += horizontal;
            if self.audio_step_acc >= 2.2 {
                self.audio_step_acc = 0.0;
                let below = IVec3::new(
                    self.player.pos.x.floor() as i32,
                    self.player.pos.y.floor() as i32 - 1,
                    self.player.pos.z.floor() as i32,
                );
                let material = material_for_block(self.world.get_block(below));
                self.audio.play(Sound::Step(material), 0.55);
            }
        } else {
            self.audio_step_acc = 0.0;
        }
        // Chuva contínua só onde ela cai de verdade (bioma), abafada
        // sob teto; fora do principal, silêncio.
        let rain_level = if self.world.dimension == Dimension::Overworld {
            self.amb_env.chuva
        } else {
            0.0
        };
        // Abrigo contínuo (v11): direta/teto/vento da mistura.
        let mistura = self.amb_mistura;
        let vento_nivel = (self.amb_env.vento[0].hypot(self.amb_env.vento[1]) / 9.0).clamp(0.0, 1.0)
            * mistura.vento;
        if self.world.dimension == Dimension::Overworld {
            self.audio.set_ambience(
                rain_level * mistura.chuva_direta + rain_level * mistura.exterior_abafado * 0.25,
                rain_level * mistura.chuva_teto,
                vento_nivel * 0.7,
            );
        } else {
            self.audio.set_ambience(0.0, 0.0, 0.0);
        }
        // Ambiente diurno/noturno espaçado, só no principal e sem chuva.
        self.audio_ambient_timer -= dt;
        if self.audio_ambient_timer <= 0.0 {
            let t = self.start.elapsed().as_secs_f32();
            self.audio_ambient_timer = 9.0 + (t * 0.37).fract() * 11.0;
            if self.world.dimension == Dimension::Overworld && rain_level <= 0.0 {
                let sound = if self.day.is_day() {
                    Sound::AmbientDay
                } else {
                    Sound::AmbientNight
                };
                self.audio.play_panned(sound, 0.5, (t * 1.3).sin() * 0.6);
            }
        }
        // Mob mais perto resmunga de vez em quando (passivo/hostil).
        self.audio_mob_timer -= dt;
        if self.audio_mob_timer <= 0.0 {
            self.audio_mob_timer = 3.5;
            let nearest = self
                .mobs
                .iter()
                .map(|m| (m, (m.pos - self.player.pos).length()))
                .filter(|(_, d)| *d < 24.0)
                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
            if let Some((mob, _)) = nearest {
                let sound = Self::mob_voice(mob.kind);
                let (listener, right) = (self.player.eye(), self.right_vec());
                self.audio.play_at(sound, listener, right, mob.pos);
            }
        }
        // Fornalha acesa/máquina trabalhando por perto: zumbido discreto.
        self.audio_machine_timer -= dt;
        if self.audio_machine_timer <= 0.0 {
            self.audio_machine_timer = 1.2;
            let near_furnace = self
                .furnaces
                .iter()
                .filter(|(_, f)| f.is_burning())
                .map(|(pos, _)| *pos)
                .find(|pos| {
                    (Vec3::new(pos.x as f32, pos.y as f32, pos.z as f32)
                        - self.player.pos)
                        .length()
                        < 12.0
                });
            let near_machine = self
                .tech
                .machines
                .iter()
                .filter(|(_, m)| m.progress_ticks > 0)
                .map(|(pos, _)| *pos)
                .find(|pos| {
                    (Vec3::new(pos.x as f32, pos.y as f32, pos.z as f32)
                        - self.player.pos)
                        .length()
                        < 12.0
                });
            if let Some(pos) = near_furnace.or(near_machine) {
                self.play_at_block(Sound::MachineHum, pos);
            }
        }
        // Chefe vivo na dimensão final: rugido espaçado.
        self.audio_boss_timer -= dt;
        if self.audio_boss_timer <= 0.0 {
            self.audio_boss_timer = 14.0;
            if self.world.dimension == Dimension::Final {
                if let Some(boss) = &self.endgame.boss {
                    let (listener, right) = (self.player.eye(), self.right_vec());
                    self.audio.play_at(Sound::Boss, listener, right, boss.pos);
                }
            }
        }

        // Obsidiana: quatro segundos em Sobrevivência. O portal do End
        // viaja imediatamente, antes de atravessar a lâmina sem colisão.
        // Ambos usam a mesma trava até sair do portal de chegada.
        let inside_final = player_in_final_portal(&self.world, self.player.pos);
        let final_travel = inside_final && self.world.dimension != Dimension::Infernal;
        let inside = inside_final || player_in_portal(&self.world, self.player.pos);
        if self.portal_travel.tick(
            inside,
            final_travel || self.survival.mode.is_creative(),
            dt.min(0.1),
        ) {
            if final_travel {
                self.travel_through_final_portal();
            } else {
                self.travel_through_portal();
            }
            // Tela de carregamento simples da troca de dimensão: o
            // mundo para por alguns frames enquanto os chunks da
            // chegada entram pelo streaming.
            let dimension_name = self.world.dimension.name().to_uppercase();
            self.start_loading(
                &format!("VIAJANDO PARA {dimension_name}"),
                PendingAction::Dimension,
            );
        }
    }

    /// Números da tela de debug F3 a partir do estado atual.
    fn debug_info(&self) -> DebugInfo {
        let pos = self.player.pos;
        let chunk = ChunkPos::from_world(pos.x.floor() as i32, pos.z.floor() as i32);
        // Bioma real por temperatura/umidade/altura (biome.rs); fora
        // do principal, o nome da dimensão. Subsolo continua avisado.
        let (bx, bz) = (pos.x.floor() as i32, pos.z.floor() as i32);
        let surface_y = self.world.surface_height(bx, bz);
        let (sky_light, _) = self.world.get_light(self.player.eye().block_pos());
        let biome = if self.world.dimension == Dimension::Infernal {
            "DIMENSAO INFERNAL".to_string()
        } else if self.world.dimension == Dimension::Final {
            "DIMENSAO FINAL".to_string()
        } else {
            let climate = self.player_column.climate(self.base_seed, bx, bz);
            let name = self.player_column.biome(self.base_seed, bx, bz).name();
            if pos.y < surface_y as f32 - 3.0 && sky_light < 8 {
                format!("{name} (SUBSOLO)")
            } else {
                format!(
                    "{name} T{:.2} U{:.2}",
                    climate.temperature, climate.humidity
                )
            }
        };
        DebugInfo {
            fps: self.fps_meter.fps(),
            frame_ms: self.fps_meter.frame_ms(),
            worst_frame_ms: self.fps_meter.worst_frame_ms(),
            chunks_loaded: self.streamer.active_count(),
            chunks_pending: self.streamer.pending_count(),
            chunks_drawn: self.last_draw.chunks_drawn,
            sections_drawn: self.last_draw.sections_drawn,
            sections_total: self.last_draw.sections_total,
            quads_drawn: self.last_draw.quads_drawn,
            mesh_queue: self.mesh_queue.len() + self.mesh_ready.len(),
            fluid_light_backlog: self.fluids.light_backlog(),
            mesh_in_flight: self.meshing.in_flight(),
            position: [pos.x, pos.y, pos.z],
            chunk: [chunk.x, chunk.z],
            biome,
            seed: self.base_seed,
            preset: self.config.preset,
            radius: self.config.radius,
            shadow_resolution: self.config.settings().shadow_resolution,
            time_of_day: self.day.time_of_day,
            shadow_sections: self.last_draw.shadow_sections,
            shadow_quads: self.last_draw.shadow_quads,
            hud_vertices: self.last_draw.hud_vertices,
            entity_vertices: self.last_draw.entity_vertices,
            cpu_update_ms: self.cpu_stages.update_ms,
            cpu_stream_ms: self.cpu_stages.stream_ms,
            cpu_hud_ms: self.cpu_stages.hud_ms,
            cpu_entities_ms: self.cpu_stages.entities_ms,
            cpu_scene_ms: self.cpu_stages.scene_ms,
            cpu_draw_ms: self.cpu_stages.draw_ms,
            digital: {
                let mut statuses: Vec<_> =
                    self.tech.digital.statuses.values().collect();
                statuses.sort_by_key(|st| (st.controller.x, st.controller.y, st.controller.z));
                if let Some(first) = statuses.first() {
                    first.summary()
                } else if !self.tech.digital.drives.is_empty()
                    || !self.tech.digital.terminals.is_empty()
                    || !self.tech.digital.cpus.is_empty()
                    || !self.tech.digital.interfaces.is_empty()
                {
                    "DIGITAL SEM CONTROLADOR".to_string()
                } else {
                    String::new()
                }
            },
            village: if self.world.dimension != Dimension::Overworld {
                String::new()
            } else {
                match self.f3_locations.borrow_mut().village(
                    self.base_seed,
                    pos.x.floor() as i32,
                    pos.z.floor() as i32,
                ) {
                    Some((center, dist)) => format!(
                        "VILA X {} Z {} DIST {:.0}",
                        center.x, center.z, dist
                    ),
                    None => "VILA NENHUMA NO RAIO".to_string(),
                }
            },
            endgame: match self.world.dimension {
                Dimension::Overworld => {
                    let (target, _) = nearest_stronghold(self.base_seed, pos);
                    format!("FORTALEZA {}", locator_hint(pos, target))
                }
                Dimension::Infernal => {
                    let center =
                        infernal_fortress_center(Dimension::Infernal.seed_for(self.base_seed));
                    format!("FORTALEZA INFERNAL {}", locator_hint(pos, center))
                }
                Dimension::Final => {
                    if self.endgame.boss_defeated {
                        "DRAGAO DERROTADO - SAIDA NO CENTRO DA ILHA".to_string()
                    } else if let Some(boss) = &self.endgame.boss {
                        format!(
                            "DRAGAO VIDA {:.0}/200 CRISTAIS {}",
                            boss.health.max(0.0),
                            self.endgame.crystals_alive()
                        )
                    } else {
                        "DRAGAO DO VAZIO".to_string()
                    }
                }
            },
            weather: if self.world.dimension != Dimension::Overworld {
                String::new()
            } else {
                let biome = self.player_column.biome(
                    self.base_seed,
                    pos.x.floor() as i32,
                    pos.z.floor() as i32,
                );
                let precip = match precipitation_at(self.weather.kind, biome) {
                    Precipitation::Rain => "CHOVENDO AQUI",
                    Precipitation::Snow => "NEVANDO AQUI",
                    Precipitation::None => {
                        if self.weather.kind.is_precipitating() {
                            "SECO AQUI (DESERTO)"
                        } else {
                            ""
                        }
                    }
                };
                format!(
                    "CLIMA {} {} {:.0}C VENTO {:.1} NEBLINA {:.2}",
                    self.weather.kind.name(),
                    precip,
                    self.amb_env.temperatura_c,
                    self.amb_env.vento[0].hypot(self.amb_env.vento[1]),
                    self.amb_env.neblina
                )
            },
            ecossistema: if self.world.dimension != Dimension::Overworld {
                String::new()
            } else if let Some(eco) = &self.eco {
                eco.linha_f3(pos.x, pos.z, self.eco_projecao.ativos())
            } else {
                "ECO OFF (TECHCRAFT_ECOSSISTEMA=1 LIGA)".to_string()
            },
            structure: if self.world.dimension != Dimension::Overworld {
                String::new()
            } else {
                match self.f3_locations.borrow_mut().structure(
                    self.base_seed,
                    pos.x.floor() as i32,
                    pos.z.floor() as i32,
                ) {
                    Some((kind, center, dist)) => format!(
                        "{} X {} Z {} DIST {:.0}",
                        kind.name(),
                        center.x,
                        center.z,
                        dist
                    ),
                    None => "ESTRUTURA NENHUMA NO RAIO".to_string(),
                }
            },
        }
    }

    fn compass_display_frame(&self) -> u8 {
        if let Some(frame) = self.compass_frame.get() { return frame; }
        let (sy, cy) = self.player.yaw.sin_cos();
        let frame = crate::compass::frame(
            self.world.dimension, self.player.pos, Vec3::new(-sy, 0.0, -cy),
            self.world_spawn, self.base_seed, (self.compass_time * 20.0) as u64,
        );
        self.compass_frame.set(Some(frame));
        frame
    }

    fn slot_view(&self, stack: Option<ItemStack>) -> SlotView {
        match stack {
            None => SlotView::default(),
            Some(stack) => {
                let def = self.items.get(stack.item);
                if stack.item == crate::item::ITEM_COMPASS {
                    return SlotView {
                        color: Some([0.82, 0.86, 0.88, 1.0]),
                        count: stack.count,
                        icon: IconKind::Compass,
                        tile: u16::from(self.compass_display_frame()),
                        custom_name:stack.name,
                        enchantments:stack.enchants,
                        ..SlotView::default()
                    };
                }
                SlotView {
                    color: def.map(|d| [d.color[0], d.color[1], d.color[2], 1.0]),
                    icon: def
                        .map(|d| {
                            classify_icon(IconHints {
                                name: d.name,
                                places_block: d.places.is_some(),
                                tool: d.tool.map(|t| match t.kind {
                                    crate::block::ToolKind::Pickaxe => {
                                        ToolKindHint::Pickaxe
                                    }
                                    crate::block::ToolKind::Axe => ToolKindHint::Axe,
                                    crate::block::ToolKind::Sword => {
                                        ToolKindHint::Sword
                                    }
                                    crate::block::ToolKind::Shovel => {
                                        ToolKindHint::Shovel
                                    }
                                    crate::block::ToolKind::Hoe => ToolKindHint::Hoe,
                                    crate::block::ToolKind::Igniter | crate::block::ToolKind::Shears => {
                                        ToolKindHint::Other
                                    }
                                }),
                                armor: d.armor.map(|a| match a.slot {
                                    crate::item::ArmorSlot::Helmet => {
                                        ArmorKindHint::Helmet
                                    }
                                    crate::item::ArmorSlot::Chestplate => {
                                        ArmorKindHint::Chestplate
                                    }
                                    crate::item::ArmorSlot::Leggings => {
                                        ArmorKindHint::Leggings
                                    }
                                    crate::item::ArmorSlot::Boots => {
                                        ArmorKindHint::Boots
                                    }
                                }),
                                is_food: d.food.is_some(),
                                tile: d.tile,
                            })
                        })
                        .unwrap_or(IconKind::Generic),
                    // Topo do bloco como cor secundária do ícone
                    // isométrico (grama verde em cima, terra do lado).
                    accent: def.and_then(|d| d.places).map(|block| {
                        let c = self.world.registry.get(block).face_color(1);
                        [c[0], c[1], c[2], 1.0]
                    }),
                    tile: def.map(|d| d.tile).unwrap_or(0),
                    count: stack.count,
                    durability_frac: match stack.durability {
                        Some(d) => def
                            .and_then(|def| def.max_durability())
                            .map(|max| d as f32 / max as f32),
                        None => None,
                    },
                    enchanted: !stack.enchants.is_empty(),
                    // Chave do ícone do pacote externo (texpack).
                    // Nome INTERNO: é a chave do ícone do pacote
                    // (texpack) — nome exibido aqui fazia o ícone
                    // cair no procedural quando o lang diferia.
                    name: def.map(|d| d.name),
                    custom_name: stack.name,
                    enchantments: stack.enchants,
                }
            }
        }
    }

    /// Luz (céu, bloco) normalizada num ponto, para entidades.
    fn light_at(&self, pos: Vec3) -> [f32; 2] {
        let (sky, block) = self.world.get_light(pos.block_pos());
        [sky as f32 / 15.0, block as f32 / 15.0]
    }

    /// Entidades para a GPU: drops (cubinhos girando), orbes de XP e
    /// mobs (modelos de caixas desenhados por código, textura procedural).
    /// Mão + item em primeira pessoa, no espaço da câmera (origem no
    /// olho, -Z para a frente). Uniforms próprios: projeção com near
    /// curto e sem névoa/sombra; luz cheia (a mão não some no escuro,
    /// só escurece um pouco com a luz do lugar).
    fn fishing_held_pose(&self) -> ([f32; 3], [f32; 3]) {
        if let Some(t) = self.fishing_use_elapsed {
            if self.held_stack().is_some_and(|stack| stack.item == crate::item::ITEM_FISHING_ROD) {
                return self.viewmodel.transform_item_use(t / crate::anim::SWING_DURATION);
            }
        }
        self.viewmodel.transform()
    }

    fn viewmodel_vertices(&self, aspect: f32, time: f32) -> (Vec<GpuVertex>, Uniforms) {
        use crate::viewmodel::{categoria, luz_da_mao, pose, sprite_atlas, Categoria};
        let (offset, rot) = self.fishing_held_pose();
        let bow_raise = if self.bow_draw.is_drawing() {
            0.10 + self.bow_draw.progress() * 0.12
        } else if self.shield.hand() == Some(crate::shield::ShieldHand::Main)
            && self.shield.is_active_in_hands(&self.survival)
        {
            0.28
        } else if self.eating.is_active() {
            let frac = self.eating.progress();
            0.10 + 0.13 * (frac * 8.0).sin().abs()
        } else {
            0.0
        };
        let base = Vec3::new(
            0.46 + offset[0] - bow_raise,
            -0.50 + offset[1] + bow_raise * 0.60,
            -0.88 + offset[2] - bow_raise * 0.28,
        );
        let light_raw = self.light_at(self.player.eye());
        let light = luz_da_mao(light_raw[0], light_raw[1]);
        let mut out = Vec::with_capacity(1024);
        // Braço/mão: caixa alongada vindo do canto inferior direito,
        // girada pelo golpe (pitch) e pelo balanço de andar.
        let skin = [0.82, 0.60, 0.44];
        let held = self.held_stack().and_then(|s| self.items.get(s.item));
        let cabo = held.filter(|d| d.tool.is_some_and(|t| t.kind == crate::block::ToolKind::Sword))
            .filter(|_| !crate::viewmodel::uv_debug_ligado())
            .and_then(|d| sprite_atlas().itens.get(&d.id))
            .and_then(|sprite| sprite.ponto_cabo);
        if cabo.is_none() {
            push_box_rot(
                &mut out,
                base + Vec3::new(0.08, -0.24, 0.20),
                Vec3::new(-0.075, -0.075, -0.26),
                Vec3::new(0.075, 0.075, 0.26),
                rot[1] - 0.35,
                rot[0] + 0.55,
                rot[2],
                crate::texture::TILE_WOOL,
                crate::texture::TILE_WOOL,
                skin,
                light,
            );
        }
        // Item segurado nas três categorias (viewmodel.rs): bloco
        // cúbico/objeto-entidade como modelo 3D, ferramenta e item
        // plano extrudados pela máscara alfa do sprite (malha em
        // cache do carregamento, nunca regenerada por frame).
        if let Some(stack) = self.held_stack() {
            if let Some(def) = self.items.get(stack.item) {
                let cat = categoria(def);
                let entity_parts = def.places.and_then(|block| {
                    if crate::block::is_bed(block) {
                        Some(crate::mob_model::bed_parts(true))
                    } else if block == crate::block::CHEST {
                        Some(crate::mob_model::chest_parts())
                    } else if block == crate::block::WITHER_SKULL {
                        Some(crate::mob_model::skull_parts())
                    } else if block == crate::block::END_CRYSTAL {
                        Some(crate::mob_model::crystal_parts())
                    } else {
                        None
                    }
                });
                if let Some(parts) = entity_parts {
                    let pb = pose(Categoria::Bloco);
                    let origin = Vec3::new(pb.pos[0] + offset[0], pb.pos[1] + offset[1], pb.pos[2] + offset[2]);
                    for part in &parts {
                        for face in crate::mob_model::part_faces(part) {
                            let n = crate::mob_model::rotate(
                                face.normal, rot[0] - 0.25, rot[1] + 0.45, rot[2],
                            );
                            for &i in &[0usize, 1, 2, 0, 2, 3] {
                                let local = face.corners[i] * pb.tamanho;
                                let p = origin
                                    + crate::mob_model::rotate(
                                        local, rot[0] - 0.25, rot[1] + 0.45, rot[2],
                                    );
                                out.push(GpuVertex {
                                    position: [p.x, p.y, p.z],
                                    normal: [n.x, n.y, n.z],
                                    color: [face.shade, face.shade, face.shade, 1.0],
                                    uv: face.uvs[i],
                                    tile: face.tile as u32,
                                    light,
                                });
                            }
                        }
                    }
                } else if cat == Categoria::Bloco {
                    // Miniatura do bloco: cubo com tile por face
                    // (topo/lateral certos, frente da máquina com o
                    // glifo do mecanismo).
                    let p = pose(cat);
                    let half = Vec3::new(p.tamanho / 2.0, p.tamanho / 2.0, p.tamanho / 2.0);
                    let block_def = def.places.map(|b| self.world.registry.get(b));
                    let tiles = match block_def {
                        Some(bd) => [
                            bd.face_tile(1),
                            bd.face_tile(-1),
                            bd.face_tile(0),
                            bd.face_tile(0),
                            bd.face_tile(0),
                            bd.face_tile(0),
                        ],
                        None => [def.tile; 6],
                    };
                    push_box_rot_tiles(
                        &mut out,
                        Vec3::new(p.pos[0] + offset[0], p.pos[1] + offset[1], p.pos[2] + offset[2]),
                        Vec3::new(-half.x, -half.y, -half.z),
                        half,
                        rot[1] + p.rot[1],
                        rot[0] + p.rot[0],
                        rot[2] + p.rot[2],
                        tiles,
                        [1.0, 1.0, 1.0],
                        light,
                    );
                } else {
                    // Plano/ferramenta: malha extrudada em cache +
                    // camada de sprite do item (pacote do David ou
                    // desenho próprio). UV_DEBUG troca o sprite pela
                    // textura diagnóstica assimétrica.
                    let atlas = sprite_atlas();
                    let (camada, malha) = if crate::viewmodel::uv_debug_ligado() {
                        (atlas.uv_debug_camada, &atlas.uv_debug_malha)
                    } else {
                        match atlas.itens.get(&def.id) {
                            Some(sprite) => (sprite.camada, &sprite.malha),
                            None => (atlas.uv_debug_camada, &atlas.uv_debug_malha),
                        }
                    };
                    let camada = if def.id == crate::item::ITEM_COMPASS
                        && !crate::viewmodel::uv_debug_ligado()
                    {
                        u32::from(crate::compass::tile(self.compass_display_frame()))
                    } else {
                        camada
                    };
                    let p = pose(cat);
                    let origin = Vec3::new(
                        p.pos[0] + offset[0],
                        p.pos[1] + offset[1],
                        p.pos[2] + offset[2],
                    );
                    let rotation = [rot[0] + p.rot[0], rot[1] + p.rot[1], rot[2] + p.rot[2]];
                    let espada = cabo.map(|_| {
                        let (deslocamento, descanso) = self.viewmodel.transform_without_swing();
                        crate::viewmodel::espada_na_mao(
                            self.viewmodel.swing_progress().unwrap_or(0.0), deslocamento, descanso)
                    });
                    let origin = espada.map_or(origin, |e| e.centro);
                    let [pitch, yaw, roll] = rotation;
                    let (sy, cy) = yaw.sin_cos();
                    let (sp, cp) = pitch.sin_cos();
                    let (sr, cr) = roll.sin_cos();
                    let rotate = |v: Vec3| {
                        if let Some(espada) = espada {
                            return espada.vetor(v);
                        }
                        let v = Vec3::new(v.x * cr - v.y * sr, v.x * sr + v.y * cr, v.z);
                        let v = Vec3::new(v.x, v.y * cp - v.z * sp, v.z * cp + v.y * sp);
                        Vec3::new(v.x * cy + v.z * sy, v.y, -v.x * sy + v.z * cy)
                    };
                    let escala = if espada.is_some() { 0.68 / p.tamanho } else { 1.0 };
                    if let Some(cabo) = cabo {
                        // O mesmo rotate/origin transforma tanto cabo quanto
                        // os quads da espada; pouso/equip/golpe não descolam.
                        let center = crate::viewmodel::centro_braco_espada(origin + rotate(cabo * escala));
                        push_box_rot(
                            &mut out, center,
                            Vec3::new(-0.075, -0.075, -0.26),
                            Vec3::new(0.075, 0.075, 0.26),
                            crate::viewmodel::BRACO_ESPADA_YAW,
                            crate::viewmodel::BRACO_ESPADA_PITCH, 0.,
                            crate::texture::TILE_WOOL, crate::texture::TILE_WOOL, skin, light,
                        );
                    }
                    for quad in malha {
                        let n = rotate(Vec3::new(quad.normal[0], quad.normal[1], quad.normal[2]));
                        for &i in &[0usize, 1, 2, 0, 2, 3] {
                            let c = quad.corners[i];
                            let pos = origin + rotate(Vec3::new(c[0], c[1], c[2]) * escala);
                            out.push(GpuVertex {
                                position: [pos.x, pos.y, pos.z],
                                normal: [n.x, n.y, n.z],
                                color: [quad.shade, quad.shade, quad.shade, 1.0],
                                uv: quad.uv[i],
                                tile: camada,
                                light,
                            });
                        }
                    }
                }
            }
        }
        if let Some(stack) = self.survival.offhand() {
            self.push_secondary_viewmodel(&mut out, stack, light);
        }
        let _ = time;
        let uniforms = Uniforms {
            mvp: perspective(VIEWMODEL_FOV_DEG.to_radians(), aspect, 0.05, 10.0),
            light_mvp: [[0.0; 4]; 4],
            camera_pos: [0.0, 0.0, 0.0, 100.0],
            fog_color: [0.0, 0.0, 0.0, 200.0],
            light_color: [1.0, 1.0, 1.0, 1.0],
            sun_dir: [0.0, 1.0, 0.0, time],
            shadow_params: [0.0, 0.0, 0.0, 0.0],
            anim_params: [0.0, 1.0, 0.0, 0.0],
            water_sprite_layers: water_sprite_layers(0),
        };
        (out, uniforms)
    }

    fn push_secondary_viewmodel(&self, out: &mut Vec<GpuVertex>, stack: ItemStack, light: [f32; 2]) {
        let Some(def) = self.items.get(stack.item) else { return; };
        let raised = self.shield.hand() == Some(crate::shield::ShieldHand::Off)
            && self.shield.is_active_in_hands(&self.survival);
        let pos = if raised { Vec3::new(-0.25, -0.26, -0.75) }
                  else { Vec3::new(-0.51, -0.55, -0.96) };
        if let Some(sprite) = crate::viewmodel::sprite_atlas().itens.get(&def.id) {
            let tile = if stack.item == crate::item::ITEM_COMPASS {
                u32::from(crate::compass::tile(self.compass_display_frame()))
            } else {
                sprite.camada
            };
            for quad in &sprite.malha {
                for &i in &[0usize, 1, 2, 0, 2, 3] {
                    let p = quad.corners[i];
                    out.push(GpuVertex {
                        position: [pos.x + p[0], pos.y + p[1], pos.z + p[2]],
                        normal: quad.normal,
                        color: [quad.shade, quad.shade, quad.shade, 1.0],
                        uv: quad.uv[i], tile, light,
                    });
                }
            }
        } else {
            // Cubo usa os tiles do atlas já montado.
            push_box(out, pos, Vec3::new(-0.12, -0.12, -0.12), Vec3::new(0.12, 0.12, 0.12),
                -0.32, def.tile, def.tile, [1.0; 3], light);
        }
    }

    fn sign_vertices(&self,out:&mut Vec<GpuVertex>,view:Option<&Frustum>){
        if self.world.sign_texts().is_empty(){return;}
        let mut cache=self.sign_cache.borrow_mut();
        if cache.len()>256{cache.clear();}
        for (&at,text) in self.world.sign_texts(){
            let id=self.world.get_block(at);
            let Some(pose)=crate::sign::SignPose::from_id(id)else{continue;};
            let center=pose.center(at);
            if (center-self.player.pos).length()>16.||view.is_some_and(|v|outside_entity_sides(v,center,0.8)){continue;}
            let side=pose.side(at,self.player.eye());
            let normal=pose.front()*if side==0{1.}else{-1.};
            let right=Vec3::new(0.,1.,0.).cross(normal);
            let row=cache.entry(at).or_insert_with(||(self.world.dimension,id,crate::sign::SignText::default(),Vec::new()));
            if row.0!=self.world.dimension||row.1!=id||&row.2!=text{
                row.0=self.world.dimension;row.1=id;row.2=text.clone();row.3.clear();
                for (face,lines) in text.sides.iter().enumerate(){
                    for (i,line) in lines.iter().enumerate(){
                        row.3.extend(crate::hud::sign_line_mesh(line).into_iter().map(|v|(face,[v[0],v[1]+0.185-i as f32*0.096])));
                    }
                }
            }
            let light=self.light_at(center);
            for &(_,xy) in row.3.iter().filter(|(face,_)|*face==side){
                let p=center+normal*0.044+right*xy[0]+Vec3::new(0.,xy[1],0.);
                out.push(GpuVertex{position:[p.x,p.y,p.z],normal:[normal.x,normal.y,normal.z],color:[0.018,0.012,0.007,1.],
                    uv:[0.5,0.5],tile:crate::texture::TILE_WOOL as u32,light});
            }
        }
    }
    fn harvest_hive_qa(&mut self,p:IVec3)->bool{
        let Some(held)=self.held_stack()else{return false;};
        if !matches!(held.item,crate::item::ITEM_SHEARS|ITEM_GLASS_BOTTLE){return false;}
        let mut colony=std::mem::take(&mut self.world.bees);
        let result=colony.harvest(&mut self.world,p);self.world.bees=colony;
        if result.is_none(){return false;}
        let slot=self.survival.inventory.selected;
        if held.item==crate::item::ITEM_SHEARS{
            if self.survival.mode==GameMode::Survival{damage_held_tool(&mut self.survival,&self.items);}
            let stack=ItemStack::new(&self.items,crate::item::ITEM_HONEYCOMB,crate::bee::QA_SHEAR_COUNT);
            self.drops.push(DroppedItem::from_block(stack,p));
        }else{
            let full=ItemStack::new(&self.items,crate::item::ITEM_HONEY_BOTTLE,1);
            if self.survival.mode==GameMode::Survival{
                self.survival.inventory.consume_from(slot,1);
                if self.survival.inventory.slots[slot].is_none(){self.survival.inventory.slots[slot]=Some(full);}
                else if let Some(left)=self.survival.inventory.add(full,&self.items){self.drop_stack(left,0.);}
            }else if self.survival.inventory.count_item(crate::item::ITEM_HONEY_BOTTLE)==0{let _=self.survival.inventory.add(full,&self.items);}
        }
        self.queue_affected(p);self.redstone.notify(p);true
    }
    fn tick_bees_qa(&mut self,targetable:bool){
        let mut colony=std::mem::take(&mut self.world.bees);
        let target=(targetable&&self.settings.difficulty!=crate::shell::Difficulty::Peaceful).then(||self.player.eye());
        let tempt=(!self.survival.is_dead()&&self.held_stack().is_some_and(|st|crate::bee::Colony::flower_food(st.item))).then(||self.player.eye());
        let streamer=&self.streamer;
        let result=colony.tick_active_qa(&mut self.world,self.day.is_day(),!self.weather.kind.is_precipitating(),target,tempt,|p|streamer.is_active(ChunkPos::from_world(p.x,p.z)));
        self.world.bees=colony;
        for p in result.changed{self.queue_affected(p);self.redstone.notify(p);}
        for p in result.births{self.particles.burst_hearts(p,crate::anim::HeartBurst::Birth);}
        if result.stings>0{
            let raw=self.hostile_damage(2.0*result.stings as f32);
            let (damage,_)=self.survival.damage_reduced(raw,&self.items);
            if damage>0.{
                use crate::shell::Difficulty;
                let secs=match self.settings.difficulty{Difficulty::Normal=>10.,Difficulty::Hard=>18.,_=>0.};
                if secs>0.{self.survival.effects.apply(crate::alchemy::EffectKind::Poison,0,secs);}
            }
        }
    }
    fn bee_hit_qa(&self,eye:Vec3,dir:Vec3,reach:f32)->Option<usize>{
        use crate::bee::Phase;
        let (i,t)=self.world.bees.bees.iter().enumerate().filter(|(_,b)|b.phase!=Phase::Inside).filter_map(|(i,b)|{
            let scale=if self.world.bees.juvenile(b.id){0.5}else{1.};
            let half=Vec3::new(0.35,0.22,0.35)*scale;
            let bb=crate::math::Aabb{min:b.pos-half,max:b.pos+half};
            ray_hit_aabb(bb,eye,dir,reach).map(|t|(i,t))
        }).min_by(|a,b|a.1.total_cmp(&b.1))?;
        if raycast(&self.world,eye,dir,reach).is_some_and(|h|h.distance<t)||nearest_mob_hit(&self.mobs,eye,dir,reach).is_some_and(|(_,d)|d<t){return None;}
        Some(i)
    }
    fn feed_bee_qa(&mut self,eye:Vec3,dir:Vec3)->bool{
        let Some(held)=self.held_stack()else{return false;};
        if !crate::bee::Colony::flower_food(held.item){return false;}
        let Some(i)=self.bee_hit_qa(eye,dir,4.)else{return false;};
        let b=self.world.bees.bees[i];
        if self.world.bees.feed_qa(b.id,held.item){
            if self.survival.mode==GameMode::Survival{self.survival.inventory.consume_from(self.survival.inventory.selected,1);}
            self.particles.burst_hearts(b.pos+Vec3::new(0.,0.3,0.),crate::anim::HeartBurst::Fed);
        }
        // Interação bloqueia colocação de flor atrás, mesmo no cooldown.
        true
    }
    fn attack_bee_qa(&mut self,eye:Vec3,dir:Vec3)->bool{
        use crate::bee::Phase;
        let Some(i)=self.bee_hit_qa(eye,dir,3.8)else{return false;};
        if self.attack_cooldown>0.{return true;}
        let dmg=crate::item::attack_damage(self.held_stack(),&self.items);
        let b=&mut self.world.bees.bees[i];b.health-=dmg;
        if b.health<=0. {let id=b.id;self.world.bees.bees.remove(i);self.world.bees.ages.remove(&id);/* item loot inexistente; XP ainda não calibrado */}
        else if b.phase!=Phase::Stung{b.phase=Phase::Angry;b.timer=0;}
        self.attack_cooldown=0.6;self.viewmodel.trigger_swing();
        if self.survival.mode==GameMode::Survival{damage_held_tool(&mut self.survival,&self.items);}
        true
    }
    fn bee_vertices_qa(&self,out:&mut Vec<GpuVertex>,view:Option<&Frustum>){
        use crate::{bee::Phase,mob_model::EntitySheet};
        for b in &self.world.bees.bees{
            if b.phase==Phase::Inside||(b.pos-self.player.pos).length()>48.||view.is_some_and(|v|outside_entity_sides(v,b.pos,0.8)){continue;}
            let sheet=match(b.phase==Phase::Angry,b.nectar){
                (false,false)=>EntitySheet::Bee,(false,true)=>EntitySheet::BeeNectar,(true,false)=>EntitySheet::BeeAngry,(true,true)=>EntitySheet::BeeAngryNectar};
            let light=self.light_at(b.pos);let(s,c)=b.yaw.sin_cos();
            let rot=|p:Vec3|Vec3::new(p.x*c+p.z*s,p.y,-p.x*s+p.z*c);
            let scale=if self.world.bees.juvenile(b.id){0.5}else{1.};
            let base=b.pos-Vec3::new(0.,0.22,0.)*scale;
            for part in crate::mob_model::bee_parts(sheet,self.start.elapsed().as_secs_f32(),b.phase==Phase::Stung){
                for f in crate::mob_model::part_faces(&part){
                    let n=rot(f.normal);
                    for i in [0,1,2,0,2,3]{let p=base+rot(f.corners[i]*scale);out.push(GpuVertex{position:[p.x,p.y,p.z],normal:[n.x,n.y,n.z],color:[f.shade,f.shade,f.shade,1.],uv:f.uvs[i],tile:f.tile as u32,light});}
                }
            }
        }
    }
    fn ship_frame_vertices(&self,out:&mut Vec<GpuVertex>,view:Option<&Frustum>) {
        use crate::item_frame::FrameState;
        if self.world.item_frames().is_empty(){return;}
        let models=crate::vanilla_data::global().map(|data|&data.models);
        let drop_layer_limit=self.gfx.as_ref().map_or(u32::MAX,|gfx|gfx.drop_layer_limit);
        for f in self.world.item_frames() {
            if f.state==FrameState::Removed || (f.center()-self.player.pos).length()>48.0
                || !f.is_supported(&self.world){continue;}
            let center=f.center();
            if view.is_some_and(|view|outside_entity_sides(view,center,0.90)){continue;}
            let mut light=self.light_at(center);
            if f.glow{light[1]=light[1].max(5./15.);}
            let wood=crate::texture::TILE_ITEM_FRAME_WOOD;
            let back=if f.glow{crate::texture::TILE_GLOW_FRAME_BACK}else{crate::texture::TILE_ITEM_FRAME_BACK};
            let n=f.normal();let(right,up)=f.plane();
            let transform=|v:[f32;3]|right*v[0]+up*v[1]+n*v[2];
            let mut surface=0.0f32;
            if let Some(quads)=models.and_then(|m|if f.glow{m.glow_frame()}else{m.item_frame()}){
                for q in quads{
                    if q.tile==back && q.normal[2]>0.99{
                        surface=surface.max(q.corners[0][2]);
                    }
                    let normal=transform(q.normal);
                    for i in [0usize,1,2,0,2,3]{
                        let p=center+transform(q.corners[i]);
                        out.push(GpuVertex{position:[p.x,p.y,p.z],normal:[normal.x,normal.y,normal.z],
                            color:[q.shade,q.shade,q.shade,1.],uv:q.uv[i],tile:u32::from(q.tile),light});
                    }
                }
            }else{
            let start=out.len();
            // Aro de bétula e fundo separado. Coordenadas no plano
            // local, inclusive teto e piso; não cria bloco colidível.
            const H:f32=0.375;
            const I:f32=0.3125;
            const Z:f32=1./32.;
            let local=Vec3::ZERO;
            for (min,max) in [
                (Vec3::new(-H,-H,-Z),Vec3::new(-I,H,Z)),
                (Vec3::new(I,-H,-Z),Vec3::new(H,H,Z)),
                (Vec3::new(-I,-H,-Z),Vec3::new(I,-I,Z)),
                (Vec3::new(-I,I,-Z),Vec3::new(I,H,Z)),
            ]{push_box(out,local,min,max,0.,wood,wood,[1.;3],light);}
            push_box(out,local,Vec3::new(-I,-I,-Z),Vec3::new(I,I,0.),0.,back,back,[1.;3],light);
            for vert in &mut out[start..]{
                let p=center+transform(vert.position);
                let normal=transform(vert.normal);
                vert.position=[p.x,p.y,p.z];vert.normal=[normal.x,normal.y,normal.z];
            }
            }
            let Some(stack)=f.stack(&self.items)else{continue;};
            let Some(def)=self.items.get(stack.item)else{continue;};
            let start=out.len();
            push_dropped_item_bounded(out,Some(def),&self.world.registry,models,
                Vec3::ZERO,0.,if f.glow{[1.,1.]}else{light},drop_layer_limit);
            let (sin,cos)=((f.rotation as f32)*std::f32::consts::FRAC_PI_4).sin_cos();
            let rotate=|v:[f32;3]|transform([v[0]*cos+v[1]*sin,-v[0]*sin+v[1]*cos,v[2]]);
            // Blocos mantêm volume do modelo local; itens planos
            // ganham a mesma textura do drop/ícone do jogador.
            let scale=if def.places.is_some(){1.0}else{1.6};
            let near=out[start..].iter().map(|v|v.position[2]).fold(0.0f32,f32::min);
            let offset=surface+0.01-near*scale;
            for vert in &mut out[start..]{
                let p=center+n*offset+rotate(vert.position)*scale;
                let normal=rotate(vert.normal);
                vert.position=[p.x,p.y,p.z];vert.normal=[normal.x,normal.y,normal.z];
            }
        }
    }

    fn shulker_vertices(&self, out:&mut Vec<GpuVertex>) {
        let purpur=crate::texture::TILE_PURPUR;
        for guard in &self.endgame.shulkers.guards {
            let p=guard.center();
            if guard.health<=0. || (p-self.player.pos).length()>48. || !self.world.is_resident(guard.pos) {continue;}
            let n=guard.outward();
            let light=self.light_at(p);
            let plate=Vec3::new(0.47-n.x.abs()*0.23,0.47-n.y.abs()*0.23,0.47-n.z.abs()*0.23);
            push_box(out,p-n*0.24,plate*-1.,plate,0.,purpur,purpur,[0.70,0.46,0.68],light);
            push_box(out,p+n*(0.24+0.5*guard.peek),plate*-1.,plate,0.,purpur,purpur,[0.93,0.69,0.93],light);
            if guard.peek>0.08 {
                let center=p+n*(0.14+0.22*guard.peek);
                let half=Vec3::new(0.20,0.20,0.20);
                push_box(out,center,half*-1.,half,0.,purpur,purpur,[0.96,0.82,0.62],light);
            }
        }
        for bolt in &self.endgame.shulkers.bolts {
            let p=bolt.pos;
            let half=Vec3::new(0.12,0.12,0.12);
            push_box(out,p,half*-1.,half,0.,crate::texture::TILE_XP_ORB,crate::texture::TILE_XP_ORB,[1.,0.78,1.],[0.6,1.]);
        }
    }

    /// Reconstrói no mundo o ponto da ponta desenhado pela câmera da mão.
    /// O fator de FOV mantém a mesma posição projetada nos dois passes.
    fn fishing_line_world_tip(&self, eye: Vec3, forward: Vec3, right: Vec3) -> Option<Vec3> {
        let id = crate::item::ITEM_FISHING_ROD;
        if self.held_stack()?.item != id || crate::viewmodel::uv_debug_ligado() {
            return None;
        }
        let sprite = crate::viewmodel::sprite_atlas().itens.get(&id)?;
        let local = sprite.ponto_ponta_vara?;
        let pose = crate::viewmodel::pose(sprite.categoria);
        let (offset, rot) = self.fishing_held_pose();
        let origin = Vec3::new(pose.pos[0] + offset[0], pose.pos[1] + offset[1], pose.pos[2] + offset[2]);
        let tip = origin + crate::mob_model::rotate(local, rot[0] + pose.rot[0],
            rot[1] + pose.rot[1], rot[2] + pose.rot[2]);
        if tip.z >= -0.1 {
            return None;
        }
        let ratio = (self.settings.fov_deg.to_radians() * 0.5).tan()
            / (VIEWMODEL_FOV_DEG.to_radians() * 0.5).tan();
        let up = right.cross(forward);
        Some(eye + right * (tip.x * ratio) + up * (tip.y * ratio) - forward * tip.z)
    }

    #[cfg(any(test, not(feature = "qa-entity-cull")))]
    fn take_entity_frame(&mut self, time: f32) -> Vec<GpuVertex> {
        self.take_entity_frame_with_view(time, None)
    }

    #[cfg(feature = "qa-entity-cull")]
    fn entity_view_for_frame(&self, mvp: crate::math::Mat4, wind: f32) -> Option<Frustum> {
        const SAMPLES: usize = 12;
        const MIN_OUTSIDE: u8 = 3;
        let drops = self.drops.len();
        let count = drops + self.orbs.len();
        if count < 32 || !wind.is_finite() || wind > 2.5 || self.in_title_background() {
            return None;
        }
        let view = Frustum::from_view_proj(mvp);
        let mut outside = 0;
        // Posição central de cada estrato, cobrindo a lista de drops e
        // XP em proporção ao número de objetos. É só uma estimativa de
        // custo: errar para qualquer lado não corta geometria visível.
        for i in 0..SAMPLES {
            let index = count * (2 * i + 1) / (2 * SAMPLES);
            let can_skip = if index < drops {
                let drop = &self.drops[index];
                outside_entity_sides(&view, drop.pos, 0.50)
                    && simple_drop_for_view(drop, self.items.get(drop.stack.item))
            } else {
                outside_entity_sides(&view, self.orbs[index - drops].pos, 0.26)
            };
            outside += u8::from(can_skip);
            if outside >= MIN_OUTSIDE {
                return Some(view);
            }
        }
        None
    }

    fn take_entity_frame_with_view(&mut self, time: f32, view: Option<&Frustum>) -> Vec<GpuVertex> {
        let scratch = std::mem::take(&mut self.entity_scratch);
        if self.in_title_background() {
            // A vista do menu não usa entidades do mundo que ficou para trás.
            Vec::new()
        } else {
            self.entity_vertices_with_view(time, scratch, view)
        }
    }

    fn recycle_entity_frame(&mut self, mut vertices: Vec<GpuVertex>) {
        // Não jogar fora a toda hora enquanto a cena estiver grande.
        // Num quadro tranquilo, o pico acima da capacidade de upload
        // deixa de reservar memória. Trocar de mundo descarta tudo.
        if vertices.capacity() > ENTITY_CAPACITY && vertices.len() <= ENTITY_CAPACITY / 4 {
            return;
        }
        vertices.clear();
        self.entity_scratch = vertices;
    }

    #[cfg(test)]
    fn entity_vertices(&self, time: f32, out: Vec<GpuVertex>) -> Vec<GpuVertex> {
        self.entity_vertices_with_view(time, out, None)
    }

    fn entity_vertices_with_view(&self, time: f32, mut out: Vec<GpuVertex>, view: Option<&Frustum>) -> Vec<GpuVertex> {
        let mut skipped_max = 0usize;
        let bobber = self.fishing.visual_bobber(self.fish_acc / crate::fishing::TICK_SECS);
        let extra = if bobber.is_some() { 72 + FISHING_LINE_SEGMENTS * 12 } else { 0 };
        let phantom_size=if self.phantom_qa.is_some() {phantom_draw::VERTICES} else {0};
        out.clear();
        out.reserve(self.drops.len() * 36 + self.mobs.len() * 360 + extra + phantom_size);
        if let Some(mut bobber) = bobber {
            let phase = self.fishing.phase();
            if matches!(phase, crate::fishing::Phase::Waiting | crate::fishing::Phase::Biting) {
                let cell = bobber.block_pos();
                let top = crate::block::fluid_height(self.world.get_block(cell)).unwrap_or(0.875);
                let dip = if phase == crate::fishing::Phase::Biting { 0.21 } else { (time*5.).sin()*0.018 };
                bobber.y = cell.y as f32 + top - dip;
            }
            let eye = self.player.eye();
            let forward = self.player.look_dir();
            let right = forward.cross(Vec3::new(0.,1.,0.)).normalized();
            let tip = self.fishing_line_world_tip(eye, forward, right)
                .unwrap_or_else(|| eye + forward * 0.68 + right * 0.36 + Vec3::new(0.,-0.25,0.));
            let light = self.light_at(bobber);
            let tile = crate::texture::TILE_WOOL;
            push_box(&mut out,bobber,Vec3::new(-0.095,-0.075,-0.095),Vec3::new(0.095,0.025,0.095),
                0.,tile,tile,[0.88,0.18,0.12],light);
            push_box(&mut out,bobber,Vec3::new(-0.095,0.025,-0.095),Vec3::new(0.095,0.105,0.095),
                0.,tile,tile,[0.95,0.95,0.9],light);
            push_fishing_line(&mut out,tip,bobber + Vec3::new(0.,0.1,0.),right,light);
        }
        self.boat_vertices(&mut out);
        self.cart_vertices(&mut out);
        self.horse_vertices(&mut out);
        self.campfire_food_vertices(&mut out);
        self.cod_vertices(&mut out,time);
        self.ship_frame_vertices(&mut out,view);
        self.sign_vertices(&mut out,view);
        self.bee_vertices_qa(&mut out,view);
        self.city_banners.append_visible(&self.world,self.player.pos,&mut out,|p| self.light_at(p));
        self.shulker_vertices(&mut out);
        self.append_phantom_qa_vertices(&mut out,time);
        #[cfg(feature = "qa-cat-arena")]
        self.append_cat_qa_vertices(&mut out);
        for piece in self.falling.active() {
            if !self.streamer.is_active(piece.chunk()) {continue;}
            let center=Vec3::new(piece.column.0 as f32+0.5,piece.y,piece.column.1 as f32+0.5);
            let tile=self.world.registry.get(piece.block).tiles[1];
            let light = self.light_at(center + Vec3::new(0., 0.5, 0.));
            if piece.block == crate::block::DRAGON_EGG {
                for (lo, hi) in crate::block::shape_boxes(piece.block) {
                    push_box(&mut out, center, Vec3::new(lo[0]-0.5,lo[1],lo[2]-0.5),
                        Vec3::new(hi[0]-0.5,hi[1],hi[2]-0.5), 0., tile, tile, [1.;3], light);
                }
            } else {
                push_box(&mut out,center,Vec3::new(-0.5,0.,-0.5),Vec3::new(0.5,1.,0.5),
                    0.,tile,tile,[1.;3],light);
            }
        }
        let drop_models = if self.drops.is_empty() { None } else {
            crate::vanilla_data::global().map(|data| &data.models)
        };
        let drop_layer_limit = self.gfx.as_ref().map_or(u32::MAX, |gfx| gfx.drop_layer_limit);
        for drop in &self.drops {
            let def = self.items.get(drop.stack.item);
            if let Some(view) = view {
                if simple_drop_for_view(drop, def) && outside_entity_sides(view, drop.pos, 0.50) {
                    skipped_max += 36;
                    continue;
                }
            }
            let seed = (drop.pos.x * 73856093.0) as i64 as u64
                ^ (drop.pos.z * 19349663.0) as i64 as u64;
            let (bob, angle) = drop_pose(drop.age, seed);
            let center = drop.pos + Vec3::new(0.0, bob, 0.0);
            push_dropped_item_bounded(&mut out, def, &self.world.registry, drop_models,
                center, angle, self.light_at(drop.pos), drop_layer_limit);
        }
        for orb in &self.orbs {
            if view.is_some_and(|view| outside_entity_sides(view, orb.pos, 0.26)) {
                skipped_max += 36;
                continue;
            }
            let bob = (time * 3.0 + orb.age * 2.0).sin() * 0.06;
            let center = orb.pos + Vec3::new(0.0, bob, 0.0);
            push_box(
                &mut out,
                center,
                Vec3::new(-0.11, -0.11, -0.11),
                Vec3::new(0.11, 0.11, 0.11),
                time * 2.5 + orb.age,
                crate::texture::TILE_XP_ORB,
                crate::texture::TILE_XP_ORB,
                [1.0, 1.0, 1.0],
                [0.55, 1.0], // brilha mesmo de noite
            );
        }
        for mob in &self.mobs {
            // Aldeão/golem longe congela e não desenha (orçamento).
            if mob.kind.is_village_mob()
                && (mob.pos - self.player.pos).length() > 80.0
            {
                continue;
            }
            self.mob_vertices(&mut out, mob);
        }
        // Projéteis em voo (bola de fogo, olho, pérola): cubinhos com
        // o tile do item/núcleo, brilhando no escuro.
        for projectile in &self.endgame.projectiles {
            let tile = match projectile.kind {
                ProjectileKind::Eye => crate::texture::TILE_EYE_OF_ENDER,
                ProjectileKind::Pearl => crate::texture::TILE_ENDER_PEARL,
                ProjectileKind::Egg => self.items.get(crate::item::ITEM_EGG).map_or(crate::texture::TILE_SAND,|def|def.tile),
                ProjectileKind::SkeletonArrow | ProjectileKind::PlayerArrow => crate::texture::TILE_ARROW,
                ProjectileKind::WitherSkull => crate::texture::TILE_WITHER_SKULL,
                ProjectileKind::SplashPotion => projectile
                    .item
                    .and_then(|item| self.items.get(item))
                    .map(|def| def.tile)
                    .unwrap_or(crate::texture::TILE_GLOWSTONE),
                _ => crate::texture::TILE_GLOWSTONE,
            };
            if matches!(projectile.kind, ProjectileKind::SkeletonArrow | ProjectileKind::PlayerArrow) {
                let dir = projectile.vel.normalized();
                let yaw = (-dir.x).atan2(-dir.z);
                push_box(
                    &mut out, projectile.pos, Vec3::new(-0.024,-0.024,-0.24),
                    Vec3::new(0.024,0.024,0.20), yaw, tile, tile, [1.0,1.0,1.0],
                    self.light_at(projectile.pos),
                );
                continue;
            }
            let half = if projectile.kind == ProjectileKind::Egg {
                0.085
            } else if projectile.kind == ProjectileKind::GhastFireball {
                0.30
            } else if projectile.kind == ProjectileKind::WitherSkull {
                0.28
            } else {
                0.16
            };
            push_box(
                &mut out,
                projectile.pos,
                Vec3::new(-half, -half, -half),
                Vec3::new(half, half, half),
                time * 4.0,
                tile,
                tile,
                [1.0, 1.0, 1.0],
                [0.6, 1.0],
            );
        }
        // Dimensão final: estrelas fixas ao redor da câmera, chefe e
        // feixes de cura dos cristais vivos até ele.
        if self.world.dimension == Dimension::Final {
            let eye = self.player.eye();
            for i in 0..180u64 {
                let h = i.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x57A2_2026;
                let yaw = (h % 6283) as f32 / 1000.0;
                let pitch = ((h >> 16) % 2000) as f32 / 1000.0 - 0.35;
                let dir = Vec3::new(
                    yaw.cos() * pitch.cos(),
                    pitch.sin(),
                    yaw.sin() * pitch.cos(),
                );
                let center = eye + dir * 120.0;
                let size = if i % 7 == 0 { 0.55 } else { 0.32 };
                push_box(
                    &mut out,
                    center,
                    Vec3::new(-size, -size, -size),
                    Vec3::new(size, size, size),
                    0.0,
                    crate::texture::TILE_STAR,
                    crate::texture::TILE_STAR,
                    [1.0, 1.0, 1.0],
                    [1.0, 1.0],
                );
            }
            if let Some(boss) = &self.endgame.boss {
                self.dragon_vertices(&mut out, boss, time);
                // Só o cristal que está curando desenha feixe.
                if let Some(crystal) = self.endgame.crystal_link.linked()
                    .and_then(|index| crystal_positions().get(index).copied()) {
                    let from = Vec3::new(
                        crystal.x as f32 + 0.5,
                        crystal.y as f32 + 0.5,
                        crystal.z as f32 + 0.5,
                    );
                    let dist = (boss.pos - from).length();
                    let steps = ((dist / 2.5) as usize).clamp(1, 28);
                    for step in 1..steps {
                        let t = step as f32 / steps as f32;
                        let center = from + (boss.pos - from) * t;
                        push_box(
                            &mut out,
                            center,
                            Vec3::new(-0.09, -0.09, -0.09),
                            Vec3::new(0.09, 0.09, 0.09),
                            time * 3.0 + step as f32,
                            crate::texture::TILE_CRYSTAL,
                            crate::texture::TILE_CRYSTAL,
                            [1.0, 1.0, 1.0],
                            [0.6, 1.0],
                        );
                    }
                }
            }
        }
        // Chefe wither e feixes dos faróis ativos (visíveis de longe
        // dentro dos chunks carregados; feixe fino até o teto do mundo).
        if let Some(boss) = &self.wither {
            self.wither_vertices(&mut out, boss, time);
        }
        // Teto de feixes desenhados: os 16 faróis mais próximos.
        let mut beam_positions: Vec<(f32, IVec3)> = self
            .beacons
            .keys()
            .filter(|pos| self.world.get_block(**pos) == crate::block::BEACON)
            .map(|pos| {
                let center = Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, pos.z as f32 + 0.5);
                ((center - self.player.pos).length(), *pos)
            })
            .filter(|(dist, _)| *dist <= 176.0)
            .collect();
        beam_positions.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, pos) in beam_positions.into_iter().take(16) {
            let pos = &pos;
            let center = Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, pos.z as f32 + 0.5);
            if beacon_level(&self.world, *pos) == 0 {
                continue;
            }
            let top = crate::chunk::WORLD_HEIGHT as f32;
            let bottom = pos.y as f32 + 1.0;
            let height = (top - bottom).max(1.0);
            push_box(
                &mut out,
                Vec3::new(center.x, bottom + height * 0.5, center.z),
                Vec3::new(-0.16, -height * 0.5, -0.16),
                Vec3::new(0.16, height * 0.5, 0.16),
                time * 0.35,
                crate::texture::TILE_BEACON_TOP,
                crate::texture::TILE_BEACON_TOP,
                [1.45, 1.45, 1.20],
                [1.0, 1.0],
            );
        }
        // Precipitação: gotas/flocos finos ao redor do jogador, teto
        // fixo por preset (orçamento da GTX 1650). Posição pseudo-
        // aleatória por índice+tempo, caindo em ciclo; só onde o céu
        // está aberto (luz do céu cheia) e no bioma certo.
        if self.world.dimension == Dimension::Overworld
            && self.weather.kind.is_precipitating()
            && self.weather.intensity > 0.2
        {
            let eye = self.player.eye();
            let biome = self.player_column.biome(
                self.base_seed,
                eye.x.floor() as i32,
                eye.z.floor() as i32,
            );
            let precip = precipitation_at(self.weather.kind, biome);
            if precip != Precipitation::None {
                let base_count = match self.config.preset {
                    GraphicsPreset::Leve => 140,
                    GraphicsPreset::Bonito => 260,
                    GraphicsPreset::Ultra => 420,
                };
                // Dose pela intensidade real da frente (v11).
                let count = (base_count as f32
                    * (0.25 + 0.75 * self.amb_env.precipitacao))
                    as usize;
                let (tile, fall_speed, half, tint) = match precip {
                    Precipitation::Snow => (
                        crate::texture::TILE_SNOW,
                        2.2,
                        Vec3::new(0.05, 0.05, 0.05),
                        [0.95, 0.97, 1.0],
                    ),
                    _ => (
                        crate::texture::TILE_WATER,
                        13.0,
                        Vec3::new(0.016, 0.34, 0.016),
                        [0.62, 0.74, 0.95],
                    ),
                };
                for i in 0..count {
                    let h = (i as u64)
                        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                        ^ 0xCA11_2026;
                    let dx = ((h % 2000) as f32 / 2000.0 - 0.5) * 36.0;
                    let dz = (((h >> 16) % 2000) as f32 / 2000.0 - 0.5) * 36.0;
                    let phase = ((h >> 32) % 1000) as f32 / 1000.0;
                    let cycle = (time * fall_speed / 18.0 + phase).fract();
                    let x = eye.x + dx;
                    let z = eye.z + dz;
                    let y = eye.y + 14.0 - cycle * 20.0;
                    let cell = Vec3::new(x, y, z).block_pos();
                    // Oclusão por heightmap (v11): gota só existe
                    // acima da superfície da coluna e com céu aberto
                    // (beiral/caverna/folha cortam sem colisão por gota).
                    if y < self.world.surface_height(cell.x, cell.z) as f32 + 0.5
                        || !exposed_to_sky(&self.world, cell)
                    {
                        continue;
                    }
                    // Mistura chuva/neve perto de 0 °C (v11): a fração
                    // do campo decide por índice, sem trocar o bioma.
                    let eh_neve = phase < self.amb_env.fracao_neve;
                    let (tile_i, half_i, tint_i) = if eh_neve {
                        (crate::texture::TILE_SNOW, Vec3::new(0.05, 0.05, 0.05), [0.95, 0.97, 1.0])
                    } else {
                        (tile, half, tint)
                    };
                    let drift = if eh_neve {
                        (time * 1.7 + phase * 6.28).sin() * 0.35
                    } else {
                        0.0
                    };
                    // Vento do campo inclina a precipitação (v11).
                    let vento_x = self.amb_env.vento[0] * 0.06;
                    let vento_z = self.amb_env.vento[1] * 0.06;
                    push_box(
                        &mut out,
                        Vec3::new(x + drift + vento_x, y, z + vento_z),
                        Vec3::new(-half_i.x, -half_i.y, -half_i.z),
                        half_i,
                        0.0,
                        tile_i,
                        tile_i,
                        tint_i,
                        [0.85, 0.25],
                    );
                }
            }
            // Raio: coluna fina brilhante enquanto o clarão dura.
            if self.weather.flash > 0.05 {
                if let Some(pos) = self.lightning_pos {
                    let ground = self
                        .world
                        .surface_height(pos.x.floor() as i32, pos.z.floor() as i32)
                        as f32;
                    for step in 0..14 {
                        let y = ground + 2.0 + step as f32 * 2.2;
                        let wiggle = ((step * 37 % 5) as f32 - 2.0) * 0.22;
                        push_box(
                            &mut out,
                            Vec3::new(pos.x + wiggle, y, pos.z),
                            Vec3::new(-0.14, -1.1, -0.14),
                            Vec3::new(0.14, 1.1, 0.14),
                            0.0,
                            crate::texture::TILE_GLOWSTONE,
                            crate::texture::TILE_GLOWSTONE,
                            [1.6, 1.6, 1.9],
                            [1.0, 1.0],
                        );
                    }
                }
            }
        }
        // Cinética: peças girando e itens da correia, só perto do
        // jogador e com teto de nós (orçamento da GTX 1650; a rotação
        // não remesha chunk nenhum).
        let eye = self.player.eye();
        let mut kinetic_nodes: Vec<(f32, IVec3)> = self
            .tech
            .kinetic
            .nodes
            .keys()
            .map(|pos| {
                let center = Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, pos.z as f32 + 0.5);
                { let d = center - eye; (d.dot(d), *pos) }
            })
            .filter(|(dist_sq, _)| *dist_sq < 48.0 * 48.0)
            .collect();
        kinetic_nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, pos) in kinetic_nodes.into_iter().take(192) {
            let block = self.world.get_block(pos);
            let Some(node) = self.tech.kinetic.nodes.get(&pos) else {
                continue;
            };
            let base = Vec3::new(pos.x as f32, pos.y as f32, pos.z as f32);
            let light = self.light_at(base + Vec3::new(0.5, 0.5, 0.5));
            for part in visual_boxes(block, node, time) {
                push_box_axis(
                    &mut out,
                    base + Vec3::new(part.center[0], part.center[1], part.center[2]),
                    Vec3::new(part.half[0], part.half[1], part.half[2]),
                    match part.axis {
                        0 => Vec3::new(1.0, 0.0, 0.0),
                        1 => Vec3::new(0.0, 1.0, 0.0),
                        _ => Vec3::new(0.0, 0.0, 1.0),
                    },
                    part.angle,
                    part.tile,
                    light,
                );
            }
            for item in &node.belt_items {
                let tile = self.items.get(item.stack.item).map(|d| d.tile).unwrap_or(0);
                push_box(
                    &mut out,
                    base + {
                        let local = belt_item_local(block, item.progress);
                        Vec3::new(local[0], local[1], local[2])
                    },
                    Vec3::new(-0.14, -0.14, -0.14),
                    Vec3::new(0.14, 0.14, 0.14),
                    time * 0.5,
                    tile,
                    tile,
                    [1.0, 1.0, 1.0],
                    light,
                );
            }
        }
        // Partículas (fragmentos/poeira): cubinhos com o tile do bloco,
        // encolhendo no fim da vida (fade sem blend no passe opaco).
        let particle_eye = self.player.eye();
        if self.world.dimension == Dimension::Final {
            for cloud in self.endgame.dragon_breath.clouds() {
                if (cloud.pos - particle_eye).length() > 48.0 { continue; }
                let count = if cloud.is_waiting() { 4 } else { 18 };
                for sample in 0..count {
                    let phase = (time * 0.55 + sample as f32 * 0.618_034).fract();
                    let angle = sample as f32 * 2.399_963;
                    let radius = cloud.radius() * phase.sqrt();
                    let point = cloud.pos + Vec3::new(angle.cos() * radius, 0.12 + phase * 0.4,
                        angle.sin() * radius);
                    if self.world.is_solid(point.block_pos()) { continue; }
                    let size = 0.055 + 0.045 * (1.0 - phase);
                    push_box(&mut out, point, Vec3::new(-size, -size, -size),
                        Vec3::new(size, size, size), angle, crate::texture::TILE_WOOL,
                        crate::texture::TILE_WOOL, [0.85, 0.17, 0.78], [0.92, 0.35]);
                }
            }
        }
        for particle in self.particles.particles() {
            let half = (particle.size * particle.alpha()).max(0.004);
            if let Some(quad) = particle.heart_quad(particle_eye) {
                for index in [0,1,2,0,2,3] {
                    let p = quad.corners[index];
                    let n = quad.normal;
                    out.push(GpuVertex {
                        position: [p.x,p.y,p.z],
                        normal: [n.x,n.y,n.z],
                        color: [1.0,1.0,1.0,1.0],
                        uv: quad.uv[index],
                        tile: u32::from(particle.tile),
                        light: [1.0,1.0],
                    });
                }
                continue;
            }
            push_box(
                &mut out,
                particle.pos,
                Vec3::new(-half, -half, -half),
                Vec3::new(half, half, half),
                particle.age * 3.0,
                particle.tile,
                particle.tile,
                particle.tint,
                self.light_at(particle.pos),
            );
        }
        // Partículas ambientes (v11): pool puro com teto por tipo
        // (folha, vaga-lume, spray, pólen, poeira, respingo),
        // posições analíticas ancoradas no mundo.
        if self.world.dimension == Dimension::Overworld {
            let eye_p = self.player.eye();
            let biome_p = self.player_column.biome(self.base_seed, eye_p.x.floor() as i32, eye_p.z.floor() as i32);
            let ctx = crate::ambience::ContextoParticulas {
                vento: self.amb_env.vento,
                chuva: self.amb_env.chuva,
                solar: self.amb_env.solar,
                umidade: self.amb_env.umidade,
                // Vegetação = copa real por perto, não só o bioma:
                // floresta vista de cima voando não gera folha no céu.
                vegetacao: (self.amb_copas.len() as f32 / 28.0).clamp(0.0, 1.0)
                    * match biome_p {
                        crate::biome::Biome::Forest | crate::biome::Biome::DarkForest | crate::biome::Biome::Jungle => 1.0,
                        crate::biome::Biome::SnowyTaiga | crate::biome::Biome::Plains => 0.8,
                        _ => 0.5,
                    },
                spray: 0.0,
                spray_ancora: None,
                altura_solo: self.world.surface_height(eye_p.x.floor() as i32, eye_p.z.floor() as i32) as f32 + 1.0,
                copas: &self.amb_copas,
            };
            let mut buffer = vec![crate::ambience::Particula::default(); crate::ambience::MAX_PARTICULAS];
            let n = crate::ambience::particulas(
                self.base_seed,
                self.amb_ms,
                [eye_p.x, eye_p.y, eye_p.z],
                &ctx,
                &mut buffer,
            );
            for particula in &buffer[..n] {
                if particula.alfa <= 0.02 {
                    continue;
                }
                let (tile_p, tint_p) = match particula.tipo {
                    crate::ambience::TipoParticula::Folha => (crate::texture::TILE_LEAVES, [0.55, 0.8, 0.4]),
                    crate::ambience::TipoParticula::VagaLume => (crate::texture::TILE_GLOWSTONE, [1.3, 1.25, 0.55]),
                    crate::ambience::TipoParticula::Spray => (crate::texture::TILE_WATER, [0.85, 0.92, 1.0]),
                    crate::ambience::TipoParticula::Polen => (crate::texture::TILE_SNOW, [1.05, 0.95, 0.6]),
                    crate::ambience::TipoParticula::Poeira => (crate::texture::TILE_SAND, [0.85, 0.72, 0.5]),
                    crate::ambience::TipoParticula::Respingo => (crate::texture::TILE_WATER, [0.7, 0.82, 1.0]),
                };
                let half_p = (particula.tamanho * particula.alfa / 2.0).max(0.004);
                push_box(
                    &mut out,
                    Vec3::new(particula.pos[0], particula.pos[1], particula.pos[2]),
                    Vec3::new(-half_p, -half_p, -half_p),
                    Vec3::new(half_p, half_p, half_p),
                    particula.fase * 3.0,
                    tile_p,
                    tile_p,
                    tint_p,
                    [0.9, 0.35],
                );
            }
        }
        // Rachadura progressiva no bloco sendo quebrado: caixa um
        // fio maior que o bloco com o tile de rachadura do estágio
        // (pixels transparentes somem no shader).
        if let Some(target) = self.breaking.target {
            if let Some(stage) = crack_stage(self.breaking.progress) {
                let tile = crate::texture::TILE_CRACK_0 + (stage * 4 / 6) as u16;
                let center = Vec3::new(
                    target.x as f32 + 0.5,
                    target.y as f32 + 0.5,
                    target.z as f32 + 0.5,
                );
                push_box(
                    &mut out,
                    center,
                    Vec3::new(-0.505, -0.505, -0.505),
                    Vec3::new(0.505, 0.505, 0.505),
                    0.0,
                    tile,
                    tile,
                    [1.0, 1.0, 1.0],
                    [1.0, 1.0],
                );
            }
        }
        // A lista original pode ter sido truncada no upload. Não antecipe
        // itens posteriores: refaça o quadro pelo caminho velho nesse caso.
        if skipped_max != 0 && out.len().saturating_add(skipped_max) > ENTITY_CAPACITY {
            return self.entity_vertices_with_view(time, out, None);
        }
        out
    }

    /// Chefes nas caixas estilo vanilla de `mob_model`
    /// (`dragon_parts`/`wither_parts`: UV de folha do pacote dele ou
    /// procedural no mesmo layout). Aqui só viramos as faces para
    /// vértices de GPU, como nos mobs — custo de um mob grande, sem
    /// passe novo (a sombra continua a do shadow map do mundo).
    fn boss_vertices(
        &self,
        out: &mut Vec<GpuVertex>,
        parts: &[crate::mob_model::MobPart],
        base: Vec3,
        yaw: f32,
        tint: [f32; 3],
        light: [f32; 2],
    ) {
        let (sin, cos) = yaw.sin_cos();
        let rotate_yaw = |v: Vec3| Vec3::new(v.x * cos + v.z * sin, v.y, -v.x * sin + v.z * cos);
        for part in parts {
            for face in crate::mob_model::part_faces(part) {
                let n = rotate_yaw(face.normal);
                for &i in &[0usize, 1, 2, 0, 2, 3] {
                    let p = base + rotate_yaw(face.corners[i]);
                    out.push(GpuVertex {
                        position: [p.x, p.y, p.z],
                        normal: [n.x, n.y, n.z],
                        color: [
                            tint[0] * face.shade,
                            tint[1] * face.shade,
                            tint[2] * face.shade,
                            1.0,
                        ],
                        uv: face.uvs[i],
                        tile: face.tile as u32,
                        light,
                    });
                }
            }
        }
    }

    fn dragon_vertices(
        &self,
        out: &mut Vec<GpuVertex>,
        boss: &crate::endgame::DragonBoss,
        time: f32,
    ) {
        let tint = if boss.hurt_timer > 0.0 {
            [1.0, 0.35, 0.35]
        } else {
            [1.0, 1.0, 1.0]
        };
        let perched = boss.phase == crate::endgame::DragonPhase::Perched;
        // Sem oscilar verticalmente no pouso; no ar o modelo mantém o mesmo relógio.
        let base = if perched { boss.pos } else {
            boss.pos + Vec3::new(0.0, (time * 5.2).sin() * 0.10, 0.0)
        };
        let parts = crate::mob_model::dragon_parts(if perched { 0.0 } else { time });
        self.boss_vertices(out, &parts, base, boss.yaw, tint, [0.62, 0.45]);
    }

    fn wither_vertices(&self, out: &mut Vec<GpuVertex>, boss: &WitherBoss, time: f32) {
        use crate::mob_model::EntitySheet;
        let tint = if boss.hurt_timer > 0.0 {
            [1.0, 0.35, 0.35]
        } else if boss.charging() {
            let pulse = 0.85 + (time * 9.0).sin() * 0.25;
            [pulse, pulse, pulse]
        } else {
            [1.0, 1.0, 1.0]
        };
        // Folha clássica por estado: invulnerável carregando,
        // armadura abaixo de meia vida, normal no resto.
        let sheet = if boss.charging() {
            EntitySheet::WitherInvulnerable
        } else if boss.projectile_immune() {
            EntitySheet::WitherArmor
        } else {
            EntitySheet::WitherBoss
        };
        let base = boss.pos + Vec3::new(0.0, (boss.age * 1.8).sin() * 0.09, 0.0);
        let parts = crate::mob_model::wither_parts(boss.age, sheet);
        let light = self.light_at(boss.pos);
        self.boss_vertices(out, &parts, base, boss.yaw, tint, light);
    }

    /// Modelo de caixas de um mob, virado para o yaw dele. A
    /// geometria mora em `mob_model.rs` (proporções clássicas,
    /// prévia headless e testes usam as mesmas caixas); aqui só
    /// viramos as faces para vértices de GPU. Apanhou, pisca vermelho.
    fn mob_vertices(&self, out: &mut Vec<GpuVertex>, mob: &Mob) {
        let mut light = self.light_at(mob.pos + Vec3::new(0.0, 0.5, 0.0));
        if mob.kind==MobKind::GlowSquid{
            light[1]=light[1].max((1.-mob.aggro_timer/5.).clamp(0.,1.));
        }
        let fuse = mob.creeper_fuse_progress();
        let tint = if fuse > 0.0 && (fuse * 12.0) as u32 % 2 == 1 {
            [1.70, 1.70, 1.70]
        } else if mob.hurt_timer > 0.0 {
            [1.0, 0.35, 0.35]
        } else {
            [1.0, 1.0, 1.0]
        };
        // Pose animada (anim.rs): pernas/braços girando no pivô,
        // cabeça olhando ao redor no idle, golpe quando o cooldown
        // de ataque acabou de disparar.
        let speed = (mob.vel.x * mob.vel.x + mob.vel.z * mob.vel.z).sqrt();
        let arm_raise = match mob.kind {
            MobKind::Zombie | MobKind::PigZombie => 1.0,
            MobKind::WitherSkeleton => 0.4,
            _ => 0.0,
        };
        let attack = if mob.attack_cooldown > 0.55 {
            Some((1.0 - (mob.attack_cooldown - 0.55) / 0.45).clamp(0.0, 1.0))
        } else {
            None
        };
        let pose = mob_pose_phase(
            self.start.elapsed().as_secs_f32(),
            mob.walk_phase,
            speed,
            mob.id,
            arm_raise,
            attack,
        );
        let params = crate::mob_model::MobModelParams {
            pose,
            swing: mob.walk_phase.sin() * 0.14,
            state: mob.state,
            profession: mob.villager.and_then(|v| v.profession),
            age: mob.age,
            aggro: mob.aggro_timer > 0.0,
        };
        let scale = mob.visual_scale();
        let base = if mob.kind.is_squid(){mob.pos}else{mob.pos + Vec3::new(0.0, pose.body_y * scale, 0.0)};
        let (sin, cos) = mob.yaw.sin_cos();
        let rotate_yaw = |v: Vec3| Vec3::new(v.x * cos + v.z * sin, v.y, -v.x * sin + v.z * cos);
        // O corpo da lula se inclina na direção do jato; a
        // rotação é da entidade inteira, não altera hitbox/malha.
        let (ps,pc)=if mob.kind.is_squid(){
            let d=mob.wander_dir;
            let horizontal=(d.x*d.x+d.z*d.z).sqrt();
            (-(horizontal.atan2(d.y))).sin_cos()
        }else{(0.,1.)};
        let is_squid=mob.kind.is_squid();
        let orient=|v:Vec3|if is_squid{rotate_yaw(Vec3::new(v.x,v.y*pc-v.z*ps,v.y*ps+v.z*pc))}else{rotate_yaw(v)};
        let pivot=if mob.kind.is_squid(){Vec3::new(0.,0.4,0.)}else{Vec3::ZERO};
        for part in crate::mob_model::live_mob_parts(mob, &params) {
            let color = crate::mob_model::wool_part_tint(mob, &part);
            let tint = std::array::from_fn::<_,3,_>(|i|tint[i]*color[i]);
            for face in crate::mob_model::part_faces(&part) {
                let n = orient(face.normal);
                // UV de folha da face (retângulo exato na folha de
                // entidade) ou tile inteiro p/ partes sem folha.
                let uvs = face.uvs;
                for &i in &[0usize, 1, 2, 0, 2, 3] {
                    let p = if is_squid{base+pivot+orient(face.corners[i]*scale-pivot)}
                        else{base+rotate_yaw(face.corners[i]*scale)};
                    out.push(GpuVertex {
                        position: [p.x, p.y, p.z],
                        normal: [n.x, n.y, n.z],
                        color: [
                            tint[0] * face.shade,
                            tint[1] * face.shade,
                            tint[2] * face.shade,
                            1.0,
                        ],
                        uv: uvs[i],
                        tile: face.tile as u32,
                        light,
                    });
                }
            }
        }
    }
}

/// Caixa girada no eixo Y ao redor de `origin`, com tile próprio na face
/// da frente (-Z local). 36 vértices, mesmo pipeline do mundo.
#[allow(clippy::too_many_arguments)]
/// Nome exibido do item/bloco: oficial do lang (pt_br) do arquivo
/// do David quando houver (vanilla_data), senão o nosso. O nome
/// interno continua sendo a chave (ícone/save/classificação).
fn nome_exibido(name: &str) -> &str {
    crate::vanilla_data::display_name_or(name)
}

const FISHING_LINE_SEGMENTS: usize = 8;
const VIEWMODEL_FOV_DEG: f32 = 70.0;

fn fishing_line_point(start: Vec3, end: Vec3, distance: f32, t: f32) -> Vec3 {
    let sag=(distance*0.03).min(0.35)*4.*t*(1.-t);
    start+(end-start)*t-Vec3::new(0.,sag,0.)
}

fn push_fishing_line(out:&mut Vec<GpuVertex>, start:Vec3, end:Vec3, right:Vec3, light:[f32;2]) {
    let delta=end-start;
    let distance=delta.length();
    if !distance.is_finite() || distance < 0.01 { return; }
    let cross=delta.cross(right);
    let axis=if cross.length()>0.001 { cross.normalized() } else { Vec3::new(0.,1.,0.) }*0.006;
    let mut from=start;
    for step in 1..=FISHING_LINE_SEGMENTS {
        let t=step as f32/FISHING_LINE_SEGMENTS as f32;
        let to=fishing_line_point(start,end,distance,t);
        push_fishing_segment(out,[from-axis,from+axis,to+axis,to-axis],light);
        from=to;
    }
}

fn push_fishing_segment(out:&mut Vec<GpuVertex>, corners:[Vec3;4], light:[f32;2]) {
    for i in [0usize,1,2,0,2,3,2,1,0,3,2,0] {
        let p=corners[i];
        out.push(GpuVertex { position: [p.x,p.y,p.z], normal: [0.,1.,0.],
            color: [0.32,0.30,0.27,1.], uv: [0.5,0.5],
            tile: crate::texture::TILE_WOOL as u32, light });
    }
}

// Itens de bloco usam os materiais já importados no atlas do mundo.
// O teto comum é seis quads. Peças não cúbicas usam limites
// explícitos e malhas de fallback convertidas só uma vez.
#[cfg(test)]
fn push_dropped_item(
    out: &mut Vec<GpuVertex>,
    item: Option<&crate::item::ItemDef>,
    blocks: &crate::block::BlockRegistry,
    models: Option<&crate::vanilla_model::ModelBake>,
    center: Vec3,
    yaw: f32,
    light: [f32; 2],
) {
    push_dropped_item_bounded(out, item, blocks, models, center, yaw, light, u32::MAX);
}

#[inline]
fn simple_drop_for_view(drop: &DroppedItem, def: Option<&crate::item::ItemDef>) -> bool {
    // Modelos de bloco do jogador podem exceder a caixa. Itens sem
    // bloco usam sprite plano (12 vértices) ou cubo de erro (36).
    drop.stack.item != crate::item::ITEM_SHULKER_BOX
        && def.is_some_and(|item| item.places.is_none())
}

#[inline]
fn outside_entity_sides(view: &Frustum, pos: Vec3, half: f32) -> bool {
    // Mantém margem para animação e normalização dos planos. Para
    // coordenadas extremas, não depende de cancelamento de floats.
    if ![pos.x, pos.y, pos.z].into_iter().all(|v| v.abs() <= 65_536.0) {
        return false;
    }
    let h = Vec3::new(half, half, half);
    !view.intersects_sides(Aabb { min: pos - h, max: pos + h })
}

#[allow(clippy::too_many_arguments)]
fn push_dropped_item_bounded(
    out: &mut Vec<GpuVertex>,
    item: Option<&crate::item::ItemDef>,
    blocks: &crate::block::BlockRegistry,
    models: Option<&crate::vanilla_model::ModelBake>,
    center: Vec3,
    yaw: f32,
    light: [f32; 2],
    drop_layer_limit: u32,
) {
    if item.is_some_and(|def| def.id == crate::item::ITEM_SHULKER_BOX) {
        if let Some(tile) = crate::viewmodel::sprite_atlas().drop_layers.get(&crate::item::ITEM_SHULKER_BOX)
            .copied().filter(|tile| u32::from(*tile) < drop_layer_limit)
        {
            static FACES: std::sync::OnceLock<Vec<crate::mob_model::MobFace>> = std::sync::OnceLock::new();
            let faces = FACES.get_or_init(|| crate::mob_model::closed_shulker_box_outer_faces().collect());
            let (sin, cos) = yaw.sin_cos();
            let rotate = |v: Vec3| Vec3::new(v.x * cos + v.z * sin, v.y, -v.x * sin + v.z * cos);
            for face in faces {
                let n = rotate(face.normal);
                for i in [0usize, 1, 2, 0, 2, 3] {
                    let p = center + rotate(face.corners[i] * 0.28);
                    out.push(GpuVertex {
                        position: [p.x, p.y, p.z], normal: [n.x, n.y, n.z],
                        color: [face.shade, face.shade, face.shade, 1.], uv: face.uvs[i],
                        tile: u32::from(tile), light,
                    });
                }
            }
            return;
        }
    }
    let flat_tile = item.and_then(|def| match def.id {
        crate::item::ITEM_WOODEN_DOOR => Some(crate::texture::TILE_OAK_DOOR_DROP),
        // Modelos de item planos; não usar geometria posicionada,
        // conexões ou o estado energizado do bloco dentro do mundo.
        crate::item::ITEM_LADDER | crate::item::ITEM_TORCH | crate::item::ITEM_REDSTONE_TORCH
        | crate::item::ITEM_RAIL | crate::item::ITEM_POWERED_RAIL
        | crate::item::ITEM_DETECTOR_RAIL | crate::item::ITEM_ACTIVATOR_RAIL => Some(def.tile),
        // Reuse the same baked item art as the held item. The legacy
        // "tile" is frequently placeholder block art: diamond points at
        // diamond ore, wheat at a crop stage, food at wool. Don't replace
        // models of actual blocks with inventory projections.
        crate::item::ITEM_SHULKER_BOX => None, // item-entidade, não é o sprite plano do casco
        _ if def.places.is_none()
            || matches!(def.id, crate::item::ITEM_REDSTONE | crate::item::ITEM_CAKE) =>
        {
            let atlas = crate::viewmodel::sprite_atlas();
            atlas.drop_layers.get(&def.id).copied().filter(|&tile| u32::from(tile) < drop_layer_limit).or_else(|| {
                atlas.itens.get(&def.id).and_then(|sprite| u16::try_from(sprite.camada).ok())
            })
        }
        crate::item::ITEM_REPEATER | crate::item::ITEM_COMPARATOR | crate::item::ITEM_CAMPFIRE
        | crate::item::ITEM_LANTERN => crate::viewmodel::sprite_atlas().drop_layers.get(&def.id).copied()
            .filter(|&tile| u32::from(tile) < drop_layer_limit),
        _ => None,
    });
    if let Some(tile) = flat_tile {
        push_flat_drop(out, center, yaw, tile, light);
        return;
    }
    let tile = item.map_or(0, |def| def.tile);
    let min = Vec3::new(-0.14, -0.14, -0.14);
    let max = Vec3::new(0.14, 0.14, 0.14);
    if let Some(placed) = item.and_then(|def| def.places) {
        use crate::block::{COBBLESTONE_WALL, FENCE_GATE_CLOSED, OAK_FENCE, STONE_STAIRS, WOOD_STAIRS};
        let connector = matches!(placed, OAK_FENCE | COBBLESTONE_WALL);
        let max_quads = match placed {
            WOOD_STAIRS | STONE_STAIRS => 12,
            // Dois postes e travessas/encaixes do modelo local fechado.
            FENCE_GATE_CLOSED => 48,
            OAK_FENCE | COBBLESTONE_WALL => crate::vanilla_model::MAX_CONNECTOR_DROP_QUADS,
            _ => 6,
        };
        if let Some(quads) = models.and_then(|models| if connector {
            models.connector_drop(placed)
        } else {
            models.quads(placed)
        })
            .filter(|quads| !quads.is_empty() && quads.len() <= max_quads)
        {
            let (sin, cos) = yaw.sin_cos();
            let rotate = |v: [f32; 3]| [v[0] * cos + v[2] * sin, v[1], -v[0] * sin + v[2] * cos];
            for q in quads {
                let normal = rotate(q.normal);
                for i in [0usize, 1, 2, 0, 2, 3] {
                    let p = rotate(q.corners[i].map(|axis| (axis - 0.5) * 0.28));
                    out.push(GpuVertex {
                        position: [center.x + p[0], center.y + p[1], center.z + p[2]],
                        normal,
                        color: [q.shade, q.shade, q.shade, 1.0],
                        uv: q.uv[i],
                        tile: u32::from(q.tile),
                        light,
                    });
                }
            }
            return;
        }
        // Reusa forma e UV do bloco neutro quando o modelo local
        // não existe; a primeira queda aquece o cache, não cada frame.
        use std::sync::OnceLock;
        use crate::meshing::Mesh;
        static WOOD: OnceLock<Mesh> = OnceLock::new();
        static STONE: OnceLock<Mesh> = OnceLock::new();
        static GATE: OnceLock<Mesh> = OnceLock::new();
        static FENCE: OnceLock<Mesh> = OnceLock::new();
        static WALL: OnceLock<Mesh> = OnceLock::new();
        let fallback = match placed {
            WOOD_STAIRS => Some(&WOOD),
            STONE_STAIRS => Some(&STONE),
            FENCE_GATE_CLOSED => Some(&GATE),
            OAK_FENCE => Some(&FENCE),
            COBBLESTONE_WALL => Some(&WALL),
            _ => None,
        };
        if let Some(cache) = fallback {
            let mesh = cache.get_or_init(|| crate::meshing::mesh_inventory_block(placed, blocks));
            debug_assert!(mesh.indices.len() <= max_quads * 6);
            let (sin, cos) = yaw.sin_cos();
            let rotate = |v: [f32; 3]| [v[0] * cos + v[2] * sin, v[1], -v[0] * sin + v[2] * cos];
            for &i in &mesh.indices {
                let v = mesh.vertices[i as usize];
                let p = rotate(v.position.map(|axis| (axis - 0.5) * 0.28));
                out.push(GpuVertex {
                    position: [center.x + p[0], center.y + p[1], center.z + p[2]],
                    normal: rotate(v.normal),
                    color: v.color,
                    uv: v.uv,
                    tile: v.tile,
                    light,
                });
            }
            return;
        }
        let [top, side, bottom] = blocks.get(placed).tiles;
        if matches!(placed, crate::block::STONE_SLAB_BOTTOM | crate::block::WOOD_SLAB_BOTTOM) {
            let first = out.len();
            push_box_yaw_tiles(out, center, Vec3::new(min.x,-0.07,min.z), Vec3::new(max.x,0.07,max.z),
                yaw, [top,bottom,side,side,side,side], [1.;3], light);
            // Mantém o recorte da metade de baixo incluso no material
            // de 16x16; somente as quatro laterais usam esse recorte.
            for vertex in &mut out[first+12..] {
                vertex.uv[1] = 0.5 + 0.5 * vertex.uv[1];
            }
            return;
        }
        if placed == crate::block::TRAPDOOR_BOTTOM_CLOSED {
            // Modelo sem pacote local: 3/16 da altura, UV lateral
            // recortado, mesmo teto de vértices de um drop cúbico.
            const HALF: f32 = 0.14 * (3.0 / 16.0);
            let first = out.len();
            push_box_yaw_tiles(out, center, Vec3::new(min.x,-HALF,min.z), Vec3::new(max.x,HALF,max.z),
                yaw, [tile; 6], [1.;3], light);
            for v in &mut out[first+12..] { v.uv[1] = 13.0/16.0 + (3.0/16.0)*v.uv[1]; }
            return;
        }
        let front = crate::block::furnace_front_tile(placed, 2, -1).unwrap_or(side);
        if crate::block::is_full_cube(placed) && (top != side || bottom != side || side != tile || front != side) {
            push_box_yaw_tiles(out, center, min, max, yaw,
                [top, bottom, front, side, side, side], [1.;3], light);
            return;
        }
    }
    push_box(out, center, min, max, yaw, tile, tile, [1.;3], light);
}

/// Plano de dois lados no mesmo passe recortado dos drops. Rotação
/// e animação são idênticas às dos drops de bloco.
fn push_flat_drop(out: &mut Vec<GpuVertex>, center: Vec3, yaw: f32, tile: u16, light: [f32; 2]) {
    let (sin, cos) = yaw.sin_cos();
    let side = Vec3::new(cos * 0.14, 0., -sin * 0.14);
    let up = Vec3::new(0., 0.14, 0.);
    let corners = [center - side - up, center + side - up, center + side + up, center - side + up];
    let uv = [[0.,1.],[1.,1.],[1.,0.],[0.,0.]];
    for (sign, order) in [(1.,[0,1,2,0,2,3]),(-1.,[0,2,1,0,3,2])] {
        for i in order {
            let p = corners[i];
            out.push(GpuVertex {
                position: [p.x, p.y, p.z],
                normal: [sin * sign, 0., cos * sign],
                color: [0.85,0.85,0.85,1.],
                uv: uv[i],
                tile: u32::from(tile),
                light,
            });
        }
    }
}

#[cfg(test)]
#[path = "block_drop_art_test.rs"]
mod block_drop_art_test;

fn push_box(
    out: &mut Vec<GpuVertex>,
    origin: Vec3,
    min: Vec3,
    max: Vec3,
    yaw: f32,
    tile: u16,
    front_tile: u16,
    tint: [f32; 3],
    light: [f32; 2],
) {
    push_box_yaw_tiles(out, origin, min, max, yaw,
        [tile, tile, front_tile, tile, tile, tile], tint, light);
}

#[allow(clippy::too_many_arguments)]
fn push_box_yaw_tiles(
    out: &mut Vec<GpuVertex>, origin: Vec3, min: Vec3, max: Vec3, yaw: f32,
    tiles: [u16; 6], tint: [f32; 3], light: [f32; 2],
) {
    let (sin, cos) = yaw.sin_cos();
    let rotate = |v: Vec3| Vec3::new(v.x * cos + v.z * sin, v.y, -v.x * sin + v.z * cos);
    // Faces: topo, fundo, frente (-Z), trás (+Z), esquerda (-X), direita (+X).
    let faces: [(Vec3, [Vec3; 4], f32, u16); 6] = [
        (Vec3::new(0.0, 1.0, 0.0), [Vec3::new(min.x, max.y, min.z), Vec3::new(min.x, max.y, max.z), Vec3::new(max.x, max.y, max.z), Vec3::new(max.x, max.y, min.z)], 1.0, tiles[0]),
        (Vec3::new(0.0, -1.0, 0.0), [Vec3::new(min.x, min.y, max.z), Vec3::new(min.x, min.y, min.z), Vec3::new(max.x, min.y, min.z), Vec3::new(max.x, min.y, max.z)], 0.50, tiles[1]),
        (Vec3::new(0.0, 0.0, -1.0), [Vec3::new(min.x, min.y, min.z), Vec3::new(min.x, max.y, min.z), Vec3::new(max.x, max.y, min.z), Vec3::new(max.x, min.y, min.z)], 0.80, tiles[2]),
        (Vec3::new(0.0, 0.0, 1.0), [Vec3::new(max.x, min.y, max.z), Vec3::new(max.x, max.y, max.z), Vec3::new(min.x, max.y, max.z), Vec3::new(min.x, min.y, max.z)], 0.80, tiles[3]),
        (Vec3::new(-1.0, 0.0, 0.0), [Vec3::new(min.x, min.y, max.z), Vec3::new(min.x, max.y, max.z), Vec3::new(min.x, max.y, min.z), Vec3::new(min.x, min.y, min.z)], 0.68, tiles[4]),
        (Vec3::new(1.0, 0.0, 0.0), [Vec3::new(max.x, min.y, min.z), Vec3::new(max.x, max.y, min.z), Vec3::new(max.x, max.y, max.z), Vec3::new(max.x, min.y, max.z)], 0.62, tiles[5]),
    ];
    for (normal, corners, shade, face_tile) in faces {
        let n = rotate(normal);
        let idx = [0usize, 1, 2, 0, 2, 3];
        let uvs = [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
        for &i in &idx {
            let p = origin + rotate(corners[i]);
            out.push(GpuVertex {
                position: [p.x, p.y, p.z],
                normal: [n.x, n.y, n.z],
                color: [tint[0] * shade, tint[1] * shade, tint[2] * shade, 1.0],
                uv: uvs[i],
                tile: face_tile as u32,
                light,
            });
        }
    }
}

/// Caixa com rotação completa (yaw/pitch/roll) em torno da origem:
/// membros de mob girando no pivô e mão/item do viewmodel. `origin` é
/// o pivô no mundo; min/max são locais ao pivô (frente = -Z).
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn push_box_rot(
    out: &mut Vec<GpuVertex>,
    origin: Vec3,
    min: Vec3,
    max: Vec3,
    yaw: f32,
    pitch: f32,
    roll: f32,
    tile: u16,
    front_tile: u16,
    tint: [f32; 3],
    light: [f32; 2],
) {
    push_box_rot_tiles(
        out, origin, min, max, yaw, pitch, roll,
        [tile, tile, front_tile, tile, tile, tile], tint, light,
    );
}

/// Caixa girada com tile por face [topo, fundo, frente, trás,
/// esquerda, direita] — bloco na mão com topo/lateral certos
/// (grama com topo verde, tronco com anéis), como no vanilla.
#[allow(clippy::too_many_arguments)]
fn push_box_rot_tiles(
    out: &mut Vec<GpuVertex>,
    origin: Vec3,
    min: Vec3,
    max: Vec3,
    yaw: f32,
    pitch: f32,
    roll: f32,
    tiles: [u16; 6],
    tint: [f32; 3],
    light: [f32; 2],
) {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let (sr, cr) = roll.sin_cos();
    // Roll (Z) -> pitch (X) -> yaw (Y), convenção frente = -Z.
    let rotate = |v: Vec3| {
        let v = Vec3::new(v.x * cr - v.y * sr, v.x * sr + v.y * cr, v.z);
        let v = Vec3::new(v.x, v.y * cp - v.z * sp, v.y * sp + v.z * cp);
        Vec3::new(v.x * cy + v.z * sy, v.y, -v.x * sy + v.z * cy)
    };
    let faces: [(Vec3, [Vec3; 4], f32, u16); 6] = [
        (Vec3::new(0.0, 1.0, 0.0), [Vec3::new(min.x, max.y, min.z), Vec3::new(min.x, max.y, max.z), Vec3::new(max.x, max.y, max.z), Vec3::new(max.x, max.y, min.z)], 1.0, tiles[0]),
        (Vec3::new(0.0, -1.0, 0.0), [Vec3::new(min.x, min.y, max.z), Vec3::new(min.x, min.y, min.z), Vec3::new(max.x, min.y, min.z), Vec3::new(max.x, min.y, max.z)], 0.55, tiles[1]),
        (Vec3::new(0.0, 0.0, -1.0), [Vec3::new(min.x, min.y, min.z), Vec3::new(min.x, max.y, min.z), Vec3::new(max.x, max.y, min.z), Vec3::new(max.x, min.y, min.z)], 0.88, tiles[2]),
        (Vec3::new(0.0, 0.0, 1.0), [Vec3::new(max.x, min.y, max.z), Vec3::new(max.x, max.y, max.z), Vec3::new(min.x, max.y, max.z), Vec3::new(min.x, min.y, max.z)], 0.70, tiles[3]),
        (Vec3::new(-1.0, 0.0, 0.0), [Vec3::new(min.x, min.y, max.z), Vec3::new(min.x, max.y, max.z), Vec3::new(min.x, max.y, min.z), Vec3::new(min.x, min.y, min.z)], 0.76, tiles[4]),
        (Vec3::new(1.0, 0.0, 0.0), [Vec3::new(max.x, min.y, min.z), Vec3::new(max.x, max.y, min.z), Vec3::new(max.x, max.y, max.z), Vec3::new(max.x, min.y, max.z)], 0.58, tiles[5]),
    ];
    for (normal, corners, shade, face_tile) in faces {
        let n = rotate(normal);
        let idx = [0usize, 1, 2, 0, 2, 3];
        let uvs = [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
        for &i in &idx {
            let p = origin + rotate(corners[i]);
            out.push(GpuVertex {
                position: [p.x, p.y, p.z],
                normal: [n.x, n.y, n.z],
                color: [tint[0] * shade, tint[1] * shade, tint[2] * shade, 1.0],
                uv: uvs[i],
                tile: face_tile as u32,
                light,
            });
        }
    }
}

/// Caixa girada ao redor de um eixo qualquer (peças cinéticas):
/// centro + meia-extensão, rotação de Rodrigues, mesmo pipeline.
fn push_box_axis(
    out: &mut Vec<GpuVertex>,
    center: Vec3,
    half: Vec3,
    axis: Vec3,
    angle: f32,
    tile: u16,
    light: [f32; 2],
) {
    let (sin, cos) = angle.sin_cos();
    let rotate = |v: Vec3| {
        v * cos + axis.cross(v) * sin + axis * (axis.dot(v) * (1.0 - cos))
    };
    let min = Vec3::new(-half.x, -half.y, -half.z);
    let max = half;
    let faces: [(Vec3, [Vec3; 4], f32); 6] = [
        (Vec3::new(0.0, 1.0, 0.0), [Vec3::new(min.x, max.y, min.z), Vec3::new(min.x, max.y, max.z), Vec3::new(max.x, max.y, max.z), Vec3::new(max.x, max.y, min.z)], 1.0),
        (Vec3::new(0.0, -1.0, 0.0), [Vec3::new(min.x, min.y, max.z), Vec3::new(min.x, min.y, min.z), Vec3::new(max.x, min.y, min.z), Vec3::new(max.x, min.y, max.z)], 0.55),
        (Vec3::new(0.0, 0.0, -1.0), [Vec3::new(min.x, min.y, min.z), Vec3::new(min.x, max.y, min.z), Vec3::new(max.x, max.y, min.z), Vec3::new(max.x, min.y, min.z)], 0.88),
        (Vec3::new(0.0, 0.0, 1.0), [Vec3::new(max.x, min.y, max.z), Vec3::new(max.x, max.y, max.z), Vec3::new(min.x, max.y, max.z), Vec3::new(min.x, min.y, max.z)], 0.70),
        (Vec3::new(-1.0, 0.0, 0.0), [Vec3::new(min.x, min.y, max.z), Vec3::new(min.x, max.y, max.z), Vec3::new(min.x, max.y, min.z), Vec3::new(min.x, min.y, min.z)], 0.76),
        (Vec3::new(1.0, 0.0, 0.0), [Vec3::new(max.x, min.y, min.z), Vec3::new(max.x, max.y, min.z), Vec3::new(max.x, max.y, max.z), Vec3::new(max.x, min.y, max.z)], 0.58),
    ];
    for (normal, corners, shade) in faces {
        let n = rotate(normal);
        let idx = [0usize, 1, 2, 0, 2, 3];
        let uvs = [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
        for &i in &idx {
            let p = center + rotate(corners[i]);
            out.push(GpuVertex {
                position: [p.x, p.y, p.z],
                normal: [n.x, n.y, n.z],
                color: [shade, shade, shade, 1.0],
                uv: uvs[i],
                tile: tile as u32,
                light,
            });
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() || self.startup_error.is_some() {
            return;
        }
        let qa = terrain_probe::Mode::from_env();
        let mut qa_entry = None;
        if qa.is_some() {
            self.refresh_worlds();
            let entry = self.worlds.iter().find(|w| w.name == terrain_probe::WORLD
                && w.seed == Some(terrain_probe::SEED)).cloned();
            let pack_start = Instant::now();
            let valid = crate::texpack::global().is_some_and(|pack| {
                use crate::texture as t;
                [t::TILE_STONE,t::TILE_DIRT,t::TILE_GRASS_TOP,t::TILE_GRASS_SIDE,
                 t::TILE_SAND,t::TILE_GRAVEL,t::TILE_LOG_SIDE,t::TILE_LEAVES,t::TILE_WATER]
                    .into_iter().all(|tile|pack.tile(tile).is_some())
            });
            crate::diag::info(&format!("Pacote Java: {:.2} ms para obter e validar (fora da medicao de quadros)",
                pack_start.elapsed().as_secs_f64()*1000.));
            if !valid || entry.is_none() {
                self.startup_error = Some("Bancada incompleta: faltou o mundo isolado ou os materiais do JAR de referência.".into());
                event_loop.exit();
                return;
            }
            qa_entry = entry;
            self.settings = Settings::default();
            self.apply_settings(false);
        }
        #[cfg(feature = "experimental-mesh-sections-app")]
        match mesh_ab::Probe::from_env(self.mesh_partial.is_some()) {
            Ok(None)=>{},
            Ok(Some(probe))=>{
                let expected=std::env::var_os("TECHCRAFT_JAVA_REF")
                    .and_then(|p|std::fs::canonicalize(p).ok());
                let valid=expected.as_ref().is_some_and(|expected|crate::texpack::global().is_some_and(|pack|{
                    use crate::texture as t;
                    std::fs::canonicalize(&pack.source_path).ok().as_ref()==Some(expected)
                        && [t::TILE_STONE,t::TILE_DIRT,t::TILE_GRASS_TOP,t::TILE_WATER]
                            .into_iter().all(|tile|pack.tile(tile).is_some())
                }));
                if qa.is_some()||!valid {
                    self.startup_error=Some("Bancada malha exige a mesma referência Java local (sem outra QA)".into());
                    event_loop.exit();return;
                }
                qa_entry=Some(probe.entry.clone());
                self.settings=Settings::default();
                self.settings.difficulty=crate::shell::Difficulty::Peaceful;
                self.apply_settings(false);
                self.mesh_ab_probe=Some(probe);
            }
            Err(error)=>{
                self.startup_error=Some(error);
                event_loop.exit();return;
            }
        }
        crate::diag::set_stage("janela: criando janela 1280x720");
        // Tela cheia persistida ja nasce aplicada (borderless no
        // monitor atual); F11/linha TELA CHEIA alternam depois.
        let mut attributes = Window::default_attributes()
            .with_title(qa.map_or(GAME_TITLE, |mode| mode.label()))
            .with_inner_size(LogicalSize::new(1280, 720));
        if self.settings.fullscreen {
            attributes = attributes.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(e) => {
                let message = format!("nao consegui criar a janela do jogo: {e}");
                crate::diag::error(&message);
                self.startup_error = Some(message);
                event_loop.exit();
                return;
            }
        };
        crate::diag::info(&format!(
            "janela criada: tamanho interno {:?}, escala {}",
            window.inner_size(),
            window.scale_factor()
        ));
        crate::diag::set_stage("gpu: inicializando (DX12, Vulkan, OpenGL/GL)");
        let mut gfx = match Gfx::new(window) {
            Ok(gfx) => gfx,
            Err(message) => {
                crate::diag::error(&message);
                self.startup_error = Some(message);
                event_loop.exit();
                return;
            }
        };
        crate::diag::set_stage("gpu: aplicando preset grafico inicial");
        gfx.apply_graphics_settings(self.config.settings());
        crate::diag::info(&format!(
            "{GAME_TITLE}: tela inicial (Jogar, Novo mundo, Configuracoes, Sair)."
        ));
        self.gfx = Some(gfx);
        #[cfg(feature = "experimental-mesh-sections-app")]
        self.mesh_device_replaced();
        self.reload_city_banners();
        // A janela nasceu no estado das configuracoes: nada a
        // reaplicar ate o jogador alternar (F11 ou configuracoes).
        self.fullscreen_applied = Some(self.settings.fullscreen);
        if let Some(entry) = qa_entry {
            #[cfg(feature = "experimental-mesh-sections-app")]
            if self.mesh_ab_probe.is_some() {
                if let Some(gfx)=&self.gfx {gfx.window.set_title("Malha A/B: preparando e aquecendo");}
            }
            self.start_loading("Preparando a mesma cena de terreno", shell_ui::PendingAction::Open(entry));
        }
        if let Some(gfx) = &self.gfx {
            gfx.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                // Fechar no meio do jogo salva o mundo atual antes.
                if matches!(
                    self.screen,
                    ShellScreen::Playing | ShellScreen::Paused | ShellScreen::Death
                ) && self.current_world.is_some()
                {
                    if !self.save_game() { return; }
                }
                event_loop.exit();
            }
            WindowEvent::Focused(focused) => {
                if !focused{if let Some(screen)=&mut self.advancement_screen{screen.release();}}
                // Alt-tab: perder o foco solta o ponteiro (cursor
                // visível fora do jogo); recuperar o foco jogando sem
                // tela aberta recaptura sozinho, sem esperar clique.
                // Em menu/pausa/morte/configurações o mouse fica livre.
                if focused {
                    if should_capture_pointer(
                        self.screen == ShellScreen::Playing,
                        self.ui_open,
                    ) {
                        self.set_grab(true);
                    }
                } else if self.grabbed {
                    self.set_grab(false);
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(screen)=&mut self.advancement_screen{screen.release();}
                if let Some(gfx) = &mut self.gfx {
                    gfx.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    // F11 alterna a tela cheia em qualquer tela
                    // (menu, jogo, digitando no terminal/bigorna) e
                    // persiste nas configuracoes.
                    if code == KeyCode::F11 {
                        if event.state == ElementState::Pressed && !event.repeat {
                            self.toggle_fullscreen();
                        }
                        if event.state == ElementState::Released {
                            self.keys.remove(&code);
                        }
                        return;
                    }
                    // Telas da casca (título/mundos/criar/configurações/
                    // pausa/morte/erro): teclado é do menu, não do jogo.
                    if self.screen != ShellScreen::Playing {
                        if event.state == ElementState::Pressed && self.shell_key(code) {
                            event_loop.exit();
                        }
                        if event.state == ElementState::Released {
                            self.keys.remove(&code);
                        }
                        return;
                    }
                    if self.advancement_screen_key(code,event.state,event.repeat){return;}
                    match event.state {
                        ElementState::Pressed => {
                            if self.sign_key(code,event.text.as_deref()){return;}
                            self.keys.insert(code);
                            if self.recipe_book_key(code,event.text.as_deref()) { return; }
                            // Inventário criativo: busca focada captura a
                            // digitação (E vira letra; Esc fecha, Enter
                            // sai do foco). Sem foco, / foca e
                            // PageUp/PageDown/setas trocam a página.
                            if self.creative_inventory_open() && !self.creative_personal {
                                if self.creative_search_focused {
                                    match code {
                                        KeyCode::Escape => self.close_ui(),
                                        KeyCode::Enter => {
                                            self.creative_search_focused = false
                                        }
                                        KeyCode::Backspace => {
                                            self.creative_search.pop();
                                            self.creative_page = 0;
                                        }
                                        KeyCode::Space => {
                                            if self.creative_search.len() < 24
                                                && !self.creative_search.is_empty()
                                            {
                                                self.creative_search.push(' ');
                                                self.creative_page = 0;
                                            }
                                        }
                                        _ => {
                                            if let Some(ch) = key_char(code) {
                                                if self.creative_search.len() < 24 {
                                                    self.creative_search.push(ch);
                                                    self.creative_page = 0;
                                                }
                                            }
                                        }
                                    }
                                    return;
                                }
                                match code {
                                    KeyCode::Slash => {
                                        self.switch_creative_tab(crate::hud::CreativeTab::Search, true);
                                        return;
                                    }
                                    KeyCode::PageDown | KeyCode::ArrowDown => {
                                        let total = self.creative_filtered().len();
                                        self.creative_page = creative_clamp_page(
                                            self.creative_page + 1,
                                            total,
                                        );
                                        return;
                                    }
                                    KeyCode::PageUp | KeyCode::ArrowUp => {
                                        self.creative_page =
                                            self.creative_page.saturating_sub(1);
                                        return;
                                    }
                                    _ => {}
                                }
                            }
                            // Terminal aberto: digitar busca (E é letra da
                            // busca; Esc fecha).
                            if self.terminal_open.is_some()
                                && !matches!(code, KeyCode::Escape)
                            {
                                // Navegação da lista (não são letras da busca).
                                if matches!(
                                    code,
                                    KeyCode::ArrowUp
                                        | KeyCode::ArrowDown
                                        | KeyCode::PageUp
                                        | KeyCode::PageDown
                                        | KeyCode::Home
                                        | KeyCode::End
                                ) {
                                    if let Some(pos) = self.terminal_open {
                                        let total = self.terminal_total(pos);
                                        match code {
                                            KeyCode::ArrowUp => {
                                                self.terminal_scroll.scroll_by(-1, total)
                                            }
                                            KeyCode::ArrowDown => {
                                                self.terminal_scroll.scroll_by(1, total)
                                            }
                                            KeyCode::PageUp => {
                                                self.terminal_scroll.page(false, total)
                                            }
                                            KeyCode::PageDown => {
                                                self.terminal_scroll.page(true, total)
                                            }
                                            KeyCode::Home => self.terminal_scroll.to_top(),
                                            _ => self.terminal_scroll.to_bottom(total),
                                        }
                                    }
                                    return;
                                }
                                match code {
                                    KeyCode::Backspace => {
                                        self.terminal_search.pop();
                                        self.terminal_scroll = TerminalScroll::new();
                                    }
                                    KeyCode::Space => {
                                        if self.terminal_search.len() < 24
                                            && !self.terminal_search.is_empty()
                                        {
                                            self.terminal_search.push(' ');
                                        }
                                    }
                                    _ => {
                                        if let Some(ch) = key_char(code) {
                                            if self.terminal_search.len() < 24 {
                                                self.terminal_search.push(ch);
                                                self.terminal_scroll = TerminalScroll::new();
                                            }
                                        }
                                    }
                                }
                                return;
                            }
                            if self.anvil_key(code,event.text.as_deref()) { return; }
                            match code {
                                KeyCode::Escape | KeyCode::KeyE if self.close_ui_key(code) => {}
                                KeyCode::Escape => {
                                    // Pausa de verdade: update para,
                                    // mundo/mobs/clima congelam.
                                    self.set_grab(false);
                                    self.goto(ShellScreen::Paused);
                                }
                                KeyCode::KeyE => self.open_personal_or_horse_equipment(),
                                KeyCode::KeyG => self.toggle_mode(),
                                KeyCode::KeyQ => self.drop_key(),
                                KeyCode::KeyR => {
                                    if self.grabbed && !self.ui_open && !self.bow_draw.is_drawing() && self.drink.is_none() {
                                        self.eating.begin(&self.survival, &self.items);
                                    }
                                }
                                KeyCode::KeyH if !self.ui_open => self.swap_secondary(),
                                KeyCode::KeyF if !self.ui_open && !self.survival.mode.is_creative() => {
                                    self.swap_secondary();
                                }
                                KeyCode::KeyF => {
                                    if self.survival.mode.is_creative() {
                                        self.player.flying = !self.player.flying;
                                        self.player.vel.y = 0.0;
                                        self.fall_peak_y = self.player.pos.y;
                                    } else {
                                        println!("Voo só no criativo: toque duplo de espaço (ou F); tecla G alterna o modo");
                                    }
                                }
                                KeyCode::KeyT => {
                                    self.day.paused = !self.day.paused;
                                    println!(
                                        "Ciclo dia/noite {}",
                                        if self.day.paused { "pausado" } else { "rodando" }
                                    );
                                }
                                KeyCode::Equal => {
                                    self.config.radius = (self.config.radius + 1).min(10);
                                    self.streamer.set_radius(self.config.radius);
                                    self.sync_settings_from_game();
                                    println!("Raio de chunks: {}", self.config.radius);
                                }
                                KeyCode::Minus => {
                                    self.config.radius = (self.config.radius - 1).max(2);
                                    self.streamer.set_radius(self.config.radius);
                                    self.sync_settings_from_game();
                                    println!("Raio de chunks: {}", self.config.radius);
                                }
                                KeyCode::KeyP => self.cycle_preset(),
                                KeyCode::KeyM => {
                                    self.audio.toggle_muted();
                                    self.sync_settings_from_game();
                                }
                                KeyCode::KeyN => {
                                    self.audio.toggle_music();
                                    self.sync_settings_from_game();
                                }
                                KeyCode::BracketLeft => {
                                    self.audio.adjust_volume(-0.1);
                                    self.sync_settings_from_game();
                                }
                                KeyCode::BracketRight => {
                                    self.audio.adjust_volume(0.1);
                                    self.sync_settings_from_game();
                                }
                                KeyCode::KeyV => {
                                    self.palette_page =
                                        (self.palette_page + 1) % CREATIVE_PALETTES.len();
                                    println!(
                                        "Paleta do criativo: {} (V alterna; slot vazio coloca).",
                                        match self.palette_page {
                                            1 => "tech (gerador, bateria, triturador, fornalha eletrica, compressor, cabo, conduite, cabo medio, conduite avancado)",
                                            2 => "digital (controlador, drive, terminal, interface, cpu, conduite, gerador, bateria, cabo; celula e item craftado)",
                                            3 => "cinetica fontes (roda dagua, manivela, motor eletrico, eixo, engrenagem, engrenagem grande, caixa de transmissao, bateria, gerador)",
                                            4 => "cinetica maquinas (moedor, prensa, misturador, serraria, correia, funil, bau, eixo, manivela)",
                                            5 => "vila (composteira, rebolo, atril, suporte de pocoes, caminho, bau, cama, porta, tocha)",
                                            6 => "dimensao final (tijolos de pedra, pedra do vazio, moldura do portal, cristal, tijolos infernais, gerador de blaze, coro, ovo, obsidiana)",
                                            7 => "biomas (neve, cacto, pinheiro, selva, acacia, arenito, tnt, placa de pressao, caldeirao)",
                                            8 => "chefe wither/farol (areia de almas, cranio wither, farol, blocos de ferro/ouro/diamante/esmeralda, bau, obsidiana)",
                                            _ => "construcao",
                                        }
                                    );
                                }
                                KeyCode::F3 => self.debug_open = !self.debug_open,
                                KeyCode::F5 => { self.save_game(); },
                                #[cfg(feature = "qa-end-native")]
                                KeyCode::F7 if !event.repeat => self.qa_end_native_key(),
                                KeyCode::F9 => self.load_save(),
                                KeyCode::Digit1 => self.select_hotbar(0),
                                KeyCode::Digit2 => self.select_hotbar(1),
                                KeyCode::Digit3 => self.select_hotbar(2),
                                KeyCode::Digit4 => self.select_hotbar(3),
                                KeyCode::Digit5 => self.select_hotbar(4),
                                KeyCode::Digit6 => self.select_hotbar(5),
                                KeyCode::Digit7 => self.select_hotbar(6),
                                KeyCode::Digit8 => self.select_hotbar(7),
                                KeyCode::Digit9 => self.select_hotbar(8),
                                _ => {}
                            }
                        }
                        ElementState::Released => {
                            self.keys.remove(&code);
                            if code == KeyCode::KeyR && !self.mouse_right {
                                self.eating.cancel();
                            }
                        }
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(gfx) = &self.gfx {
                    let w = gfx.config.width.max(1) as f32;
                    let h = gfx.config.height.max(1) as f32;
                    self.mouse_ndc = (
                        position.x as f32 / w * 2.0 - 1.0,
                        1.0 - position.y as f32 / h * 2.0,
                    );
                    if let Some(screen)=&mut self.advancement_screen{
                        screen.move_mouse(w as u32,h as u32,self.mouse_ndc);
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => self.scroll_wheel(delta),
            WindowEvent::MouseInput { state, button, .. } => match state {
                ElementState::Pressed => {
                    if self.screen != ShellScreen::Playing {
                        if button == MouseButton::Left && self.shell_click() {
                            event_loop.exit();
                        }
                    } else if self.ui_open {
                        match button {
                            MouseButton::Left => self.ui_click(false),
                            MouseButton::Right => self.ui_click(true),
                            _ => {}
                        }
                    } else if !self.grabbed {
                        self.set_grab(true);
                    } else {
                        match button {
                            MouseButton::Left => {
                                if !self.mouse_left { self.egg_attack_locked = false; }
                                self.mouse_left = true;
                            }
                            MouseButton::Middle => { self.pick_look_block(); }
                            MouseButton::Right => {
                                self.mouse_right = true;
                                self.place_timer = 0.25;
                                self.viewmodel.trigger_swing();
                                self.use_right(true);
                            }
                            _ => {}
                        }
                    }
                }
                ElementState::Released => match button {
                    MouseButton::Left => {
                        if let Some(screen)=&mut self.advancement_screen{screen.release();}
                        self.mouse_left = false;
                        self.egg_attack_locked = false;
                        self.breaking.reset();
                    }
                    MouseButton::Right => {
                        let was_held = std::mem::replace(&mut self.mouse_right, false);
                        self.shield.cancel();
                        if !self.keys.contains(&KeyCode::KeyR) {
                            self.eating.cancel();
                        }
                        if was_held && self.screen == ShellScreen::Playing && self.grabbed
                            && !self.ui_open && !self.survival.is_dead()
                        {
                            if let Some(arrow) = self.bow_draw.release(
                                &mut self.survival.inventory, self.survival.mode,
                                self.player.eye(), self.player.look_dir(),
                            ) {
                                self.endgame.projectiles.push(arrow);
                                self.audio.play(Sound::BowShoot, 0.65);
                            }
                        } else {
                            self.bow_draw.cancel();
                        }
                    }
                    _ => {}
                },
            },
            WindowEvent::RedrawRequested => {
                // Atualizador: coletar todo frame, independente da
                // tela. (Antes o poll morava dentro de update(), que
                // só roda jogando: na tela inicial o manifesto nunca
                // era coletado e o botão ATUALIZAR nunca nascia.)
                self.poll_updater();
                self.compass_frame.set(None);
                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f32();
                self.last_frame = now;
                self.fps_meter.update(dt);
                if self.screen == ShellScreen::Playing && self.grabbed && !self.ui_open {
                    if let Some(probe) = &mut self.snapshot_probe {
                        probe.frame(dt * 1000.0,self.snapshot_legacy);
                    }
                }
                // Pausa/morte/configurações do pause: o mundo para de
                // verdade (sem update, sem streaming). Título: só o
                // panorama anda (relógio devagar + streaming do fundo).
                let frozen = matches!(self.screen, ShellScreen::Paused | ShellScreen::Death)
                    || (matches!(self.screen, ShellScreen::Settings | ShellScreen::Error)
                        && self.settings_from_pause);
                // Tempos de CPU por etapa (F3): é o que separa gargalo
                // de CPU de gargalo de GPU numa foto do David.
                let t_update = Instant::now();
                if self.screen == ShellScreen::Playing {
                    self.update(dt);
                    if self.terrain_probe.is_some() { self.day.time_of_day = 0.32; }
                    #[cfg(feature = "experimental-mesh-sections-app")]
                    if self.mesh_ab_probe.as_ref().is_some_and(|p|p.pending()
                        && self.current_world.as_ref().is_some_and(|w|w.slug==p.entry.slug&&w.name==p.entry.name)) {
                        self.day.time_of_day=0.32;
                        self.weather.kind=WeatherKind::Clear;
                        self.weather.remaining=360.;
                        self.weather.intensity=0.;
                        self.weather.flash=0.;
                    }
                } else if self.in_title_background() {
                    self.day.advance(dt.min(0.1) * 0.25);
                    self.audio.set_rain(0.0);
                    self.audio.update(dt);
                } else {
                    self.audio.update(dt);
                }
                let cpu_update_ms = t_update.elapsed().as_secs_f32() * 1000.0;
                let t_stream = Instant::now();
                if !frozen {
                    // Um orçamento de tempo só para todo o streaming do
                    // frame (inserir + upload + snapshot): é ele que
                    // impede o STR de disputar com o desenho.
                    self.plan_streaming();
                    self.collect_mesh_results();
                    let eligible = [
                        self.generation.in_flight() > 0,
                        !self.mesh_ready.is_empty(),
                        !self.mesh_queue.is_empty()
                            && self.meshing.in_flight() < self.config.settings().mesh_in_flight,
                    ];
                    let order = self.stream_scheduler.begin_frame(eligible);
                    let mut budget = FrameBudget::new(eligible, self.stream_scheduler.est_ms());
                    let mut served = [false; 3];
                    for queue in order {
                        let done = match queue {
                            StreamQueue::Insert => self.insert_ready(&mut budget),
                            StreamQueue::Upload => self.upload_ready(&mut budget),
                            StreamQueue::Snapshot => self.submit_snapshots(&mut budget),
                        };
                        served[queue as usize] = done > 0;
                    }
                    self.stream_scheduler.end_frame(eligible, served, &budget);
                }
                let cpu_stream_ms = t_stream.elapsed().as_secs_f32() * 1000.0;
                let t_scene = Instant::now();
                if self.gfx.is_some() {
                    let aspect = self
                        .gfx
                        .as_ref()
                        .map(|g| g.config.width as f32 / g.config.height as f32)
                        .unwrap_or(16.0 / 9.0);
                    let (eye, look_dir) = if self.in_title_background() {
                        self.panorama_camera()
                    } else {
                        (self.player.eye(), self.player.look_dir())
                    };
                    // Fora do principal: névoa/luz fixas da dimensão,
                    // sem ciclo dia/noite e sem sombra de sol.
                    let infernal = self.world.dimension != Dimension::Overworld;
                    let mut sky = self
                        .world
                        .dimension
                        .fixed_sky_color()
                        .unwrap_or_else(|| self.day.sky_color());
                    let mut light = self
                        .world
                        .dimension
                        .fixed_light_color()
                        .unwrap_or_else(|| self.day.light_color());
                    // Bioma + clima tingem céu/névoa/luz no principal:
                    // névoa puxa para a cor do bioma, chuva escurece e
                    // acinzenta, raio dá clarão. Tudo mistura suave pela
                    // intensidade (sem corte seco).
                    let mut weather_fog = 1.0f32;
                    if self.world.dimension == Dimension::Overworld {
                        let biome = self.player_column.biome(
                            self.base_seed,
                            eye.x.floor() as i32,
                            eye.z.floor() as i32,
                        );
                        let fog_tint = biome.fog_tint();
                        // Tint de bioma contido (0.16, era 0.28): com
                        // 0.28 a névoa de floresta esverdeava/acinzentava
                        // troncos distantes nas fotos reais.
                        for i in 0..3 {
                            sky[i] = sky[i] * 0.84 + fog_tint[i] * sky[i].max(0.25) * 0.16;
                        }
                        let darkness = self.weather.darkness();
                        if darkness > 0.0 {
                            let gray = (sky[0] + sky[1] + sky[2]) / 3.0;
                            for i in 0..3 {
                                sky[i] = (sky[i] * 0.45 + gray * 0.55) * (1.0 - darkness * 0.75);
                                light[i] *= 1.0 - darkness * 0.55;
                            }
                            weather_fog = 1.0 - darkness * 0.45;
                        }
                        if self.weather.flash > 0.0 {
                            let f = self.weather.flash;
                            for i in 0..3 {
                                sky[i] = (sky[i] + f * 0.55).min(1.0);
                                light[i] = (light[i] + f * 0.5).min(1.3);
                            }
                        }
                    }
                    // Visao noturna: clareia ceu/névoa/luz so no desenho
                    // (a luz do mundo nao muda); pisca suave no fim.
                    if let Some(effect) =
                        self.survival.effects.get(EffectKind::NightVision)
                    {
                        let fade = if effect.remaining < 10.0 {
                            0.75 + 0.25 * (self.start.elapsed().as_secs_f32() * 6.0).sin()
                        } else {
                            1.0
                        };
                        for i in 0..3 {
                            sky[i] = (sky[i] + (0.55 - sky[i]).max(0.0) * fade).min(1.0);
                            light[i] = (light[i] + (1.05 - light[i]).max(0.0) * fade).min(1.3);
                        }
                    }
                    let settings = self.config.settings();
                    // Névoa do preset, terminando antes da borda do raio
                    // ativo para chunk aparecendo não dar "pop".
                    let (fog_start_frac, fog_end_frac) =
                        if self.world.dimension == Dimension::Final {
                            // Névoa própria da final: fecha mais cedo,
                            // céu escuro atrás da ilha.
                            (settings.fog_start_frac * 0.45, settings.fog_end_frac * 0.82)
                        } else {
                            (settings.fog_start_frac, settings.fog_end_frac)
                        };
                    let mut fog_end = self.config.radius as f32 * 16.0 * fog_end_frac * weather_fog;
                    let mut fog_start =
                        self.config.radius as f32 * 16.0 * fog_start_frac * weather_fog;
                    let camera_far = fog_end + 160.0;
                    let underwater = self.screen == ShellScreen::Playing
                        && crate::meshing::camera_underwater(
                            |[x,y,z]| self.world.get_block(IVec3::new(x,y,z)), eye,
                        );
                    if underwater {
                        let at = IVec3::new(eye.x.floor() as i32, eye.y.floor() as i32, eye.z.floor() as i32);
                        let (sky_light, block_light) = self.world.get_light(at);
                        let local = crate::perf::WaterViewFog::from_light(
                            sky_light, block_light, light[0],
                            self.survival.effects.get(EffectKind::NightVision).is_some(),
                        );
                        sky = local.color;
                        fog_start = local.start;
                        fog_end = fog_end.min(local.end);
                    }
                    // Sombra do sol: só de dia e se o preset liga. O mapa
                    // cobre shadow_distance ao redor do jogador, com o
                    // centro encaixado na grade de texels (sem tremer).
                    let sun_dir = self.day.sun_direction();
                    let shadow_enabled = settings.shadow_resolution > 0
                        && !infernal
                        && self.day.sun_elevation() > 0.03
                        && self.weather.darkness() < 0.25;
                    let texel_world = if settings.shadow_resolution > 0 {
                        settings.shadow_distance * 2.0 / settings.shadow_resolution as f32
                    } else {
                        0.0
                    };
                    let light_mvp_current = light_space_matrix(
                        self.player.pos,
                        sun_dir,
                        settings.shadow_distance.max(1.0),
                        texel_world,
                    );
                    // Cache do shadow map: na maioria dos frames o mapa
                    // anterior serve e o passe nem roda. A matriz dos
                    // uniforms é a do mapa (cache), não a atual.
                    let (light_mvp, shadow_redraw) = match &mut self.gfx {
                        Some(gfx) => gfx.shadow_cache.decide(
                            shadow_enabled,
                            settings.shadow_resolution,
                            light_mvp_current,
                            self.start.elapsed().as_secs_f32(),
                        ),
                        None => (light_mvp_current, false),
                    };
                    let uniforms = Uniforms {
                        mvp: mat_mul(
                            self.world_projection(aspect,camera_far),
                            view_matrix(eye, look_dir),
                        ),
                        light_mvp,
                        camera_pos: [eye.x, eye.y, eye.z, fog_start],
                        fog_color: [sky[0], sky[1], sky[2], fog_end],
                        light_color: [light[0], light[1], light[2], settings.saturation],
                        sun_dir: [sun_dir.x, sun_dir.y, sun_dir.z, self.start.elapsed().as_secs_f32()],
                        shadow_params: [
                            if shadow_enabled { 1.0 } else { 0.0 },
                            if settings.shadow_resolution > 0 {
                                1.0 / settings.shadow_resolution as f32
                            } else {
                                0.0
                            },
                            settings.shadow_strength,
                            0.0008,
                        ],
                        anim_params: [settings.wind_sway * (0.35 + (self.amb_env.vento[0].hypot(self.amb_env.vento[1]) / 7.0).min(1.4)), 1.0, if underwater { 0.0 } else { self.amb_env.neblina }, crate::ambience::NEBLINA_Y_MEIO],
                        water_sprite_layers: water_sprite_layers((self.start.elapsed().as_secs_f64() * 20.0) as u32),
                    };
                    // Occlusion culling conservador por seção (preset pode
                    // desligar; aí vale só o frustum por seção). Cacheado:
                    // a BFS só recalcula quando a seção da câmera, os
                    // chunks na GPU, o conjunto ativo ou o raio mudam —
                    // parado olhando a floresta, custo zero por frame.
                    let visible = if settings.occlusion_culling {
                        let version = self.gfx.as_ref().map(|g| g.chunk_version).unwrap_or(0);
                        let active_count = self.streamer.active_count();
                        let radius = self.config.radius;
                        let gfx_ref = &self.gfx;
                        let streamer_ref = &self.streamer;
                        Some(self.visible_cache.get_or_compute(
                            eye,
                            version,
                            active_count,
                            radius,
                            || {
                                let connectivity = gfx_ref
                                    .as_ref()
                                    .map(|g| g.connectivity_map())
                                    .unwrap_or_default();
                                visible_sections(
                                    eye,
                                    &connectivity,
                                    &streamer_ref.active_positions(),
                                )
                            },
                        ))
                    } else {
                        None
                    };
                    let t_hud = Instant::now();
                    let scene_before = t_hud.duration_since(t_scene);
                    let mut split_hotbar = false;
                    let mut hud = if self.screen != ShellScreen::Playing {
                        self.shell_hud(aspect)
                    } else if let Some(screen)=self.advancement_screen.as_ref(){
                        let (width,height)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));
                        screen.draw(width,height,self.mouse_ndc,crate::texpack::global())
                    } else if let Some(edit)=self.sign_edit.as_ref() {
                        crate::hud::sign_edit_hud(edit,aspect)
                    } else if self.ui_open && self.trade_open.is_some() {
                        let villager_id = self.trade_open.expect("conferido acima");
                        let layout = trade_layout(aspect);
                        let inventory_views: [SlotView; 36] =
                            self.survival.inventory.slots.map(|s| self.slot_view(s));
                        let data = self
                            .mobs
                            .iter()
                            .find(|m| m.id == villager_id)
                            .and_then(|m| m.villager);
                        let (title, subtitle, views) = match data {
                            Some(data) => match data.profession {
                                Some(profession) => {
                                    let offers = trade_offers(profession);
                                    let views: Vec<TradeOfferView> = offers
                                        .iter()
                                        .enumerate()
                                        .map(|(i, offer)| {
                                            let cost = effective_cost(&data, i, offer);
                                            let cost_name = self
                                                .items
                                                .get(offer.cost_item)
                                                .map(|d| nome_exibido(d.name))
                                                .unwrap_or("item");
                                            let result_name = self
                                                .items
                                                .get(offer.result_item)
                                                .map(|d| nome_exibido(d.name))
                                                .unwrap_or("item");
                                            TradeOfferView {
                                                cost: self.slot_view(Some(ItemStack::new(
                                                    &self.items,
                                                    offer.cost_item,
                                                    cost,
                                                ))),
                                                result: self.slot_view(Some(ItemStack::new(
                                                    &self.items,
                                                    offer.result_item,
                                                    offer.result_count,
                                                ))),
                                                label: format!(
                                                    "{} {} = {} {}",
                                                    cost,
                                                    cost_name.to_uppercase(),
                                                    offer.result_count,
                                                    result_name.to_uppercase()
                                                ),
                                                uses: data.uses[i],
                                                max_uses: offer.max_uses,
                                                locked: data.level < offer.level,
                                                affordable: self
                                                    .survival
                                                    .inventory
                                                    .count_plain_item(offer.cost_item)
                                                    >= cost as u32,
                                            }
                                        })
                                        .collect();
                                    (
                                        format!(
                                            "{} - NÍVEL {} {}",
                                            profession.name().to_uppercase(),
                                            data.level,
                                            level_name(data.level).to_uppercase()
                                        ),
                                        format!(
                                            "XP de comércio {} - preço sobe com uso, descansa de dia na estação",
                                            data.xp
                                        ),
                                        views,
                                    )
                                }
                                None => (
                                    "ALDEÃO SEM PROFISSÃO".to_string(),
                                    "Coloque uma estação de trabalho perto dele".to_string(),
                                    Vec::new(),
                                ),
                            },
                            None => ("ALDEAO".to_string(), String::new(), Vec::new()),
                        };
                        build_trade_ui(
                            aspect,
                            &layout,
                            &title,
                            &subtitle,
                            &views,
                            &inventory_views,
                            self.cursor_stack.map(|s| self.slot_view(Some(s))),
                            self.mouse_ndc,
                        )
                    } else if self.ui_open && self.enchant_open.is_some() {
                        let pos = self.enchant_open.expect("conferido acima");
                        let (layout,pack) = self.enchant_layout_for();
                        let inventory_views: [SlotView; 36] =
                            self.survival.inventory.slots.map(|s| self.slot_view(s));
                        let state = self.enchanting.get(&pos).copied().unwrap_or_default();
                        let (option_views,power) = self.enchant_option_views(pos, state);
                        let item=self.slot_view(state.item);
                        let lapis=self.slot_view(state.lapis);
                        let cursor=self.cursor_stack.map(|s| self.slot_view(Some(s)));
                        pack.and_then(|pack|crate::hud::build_java_enchant_ui(
                            aspect,&layout,&inventory_views,item,lapis,&option_views,cursor,self.mouse_ndc,pack,
                        )).unwrap_or_else(||build_enchant_ui(
                            aspect,&layout,&inventory_views,item,lapis,&option_views,power,cursor,self.mouse_ndc,
                        ))
                    } else if self.ui_open && self.anvil_open.is_some() {
                        let pos = self.anvil_open.expect("conferido acima");
                        let (layout,pack) = self.anvil_layout_for();
                        let inventory_views: [SlotView; 36] =
                            self.survival.inventory.slots.map(|s| self.slot_view(s));
                        let state = self.anvils.get(&pos).cloned().unwrap_or_default();
                        let preview = state.preview(&self.items);
                        let creative = self.survival.mode.is_creative();
                        let cost = preview.map(|p| p.level_cost);
                        let too_expensive = !creative && cost.is_some_and(|n| n > ANVIL_MAX_COST);
                        let affordable = creative || cost.is_some_and(|n|
                            !too_expensive && self.survival.experience.level >= n);
                        let [left,right,output] = [state.left,state.right,preview.map(|p| p.output)]
                            .map(|stack| self.slot_view(stack));
                        let cursor = self.cursor_stack.map(|s| self.slot_view(Some(s)));
                        pack.and_then(|pack| crate::hud::build_java_anvil_ui(
                            aspect,&layout,&inventory_views,left,right,
                            if too_expensive { SlotView::default() } else { output },
                            &state.rename,cost,too_expensive,affordable,cursor,self.mouse_ndc,pack,
                        )).unwrap_or_else(|| build_anvil_ui(
                            aspect,&layout,&inventory_views,left,right,output,&state.rename,
                            cost,too_expensive,cursor,self.mouse_ndc,
                        ))
                    } else if self.ui_open && self.terminal_open.is_some() {
                        let pos = self.terminal_open.expect("conferido acima");
                        let layout = terminal_layout(aspect);
                        let inventory_views: [SlotView; 36] =
                            self.survival.inventory.slots.map(|s| self.slot_view(s));
                        let entries = self.tech.digital.entries(
                            &self.world,
                            &self.tech.machines,
                            pos,
                            &self.terminal_search,
                            &self.items,
                        );
                        self.terminal_scroll.clamp(entries.len());
                        let range = self.terminal_scroll.visible_range(entries.len());
                        let views: Vec<TerminalEntryView> = entries[range]
                            .iter()
                            .map(|entry| {
                                let def = self.items.get(entry.item);
                                TerminalEntryView {
                                    name: def.map(|d| d.name.to_string()).unwrap_or_default(),
                                    count: entry.count,
                                    craftable: entry.craftable,
                                    color: def
                                        .map(|d| [d.color[0], d.color[1], d.color[2], 1.0])
                                        .unwrap_or([0.5, 0.5, 0.5, 1.0]),
                                }
                            })
                            .collect();
                        let status = self.digital_status_text(pos);
                        build_terminal_ui(
                            aspect,
                            &layout,
                            &views,
                            self.terminal_scroll,
                            entries.len(),
                            &self.terminal_search,
                            &status,
                            &inventory_views,
                            self.cursor_stack.map(|s| self.slot_view(Some(s))),
                            self.mouse_ndc,
                        )
                    } else if self.ui_open && self.cpu_open.is_some() {
                        let pos = self.cpu_open.expect("conferido acima");
                        let layout = cpu_layout(aspect);
                        let inventory_views: [SlotView; 36] =
                            self.survival.inventory.slots.map(|s| self.slot_view(s));
                        let grid_views: [SlotView; 9] =
                            self.cpu_grid.map(|s| self.slot_view(s));
                        let cells: Vec<Option<ItemStack>> = self.cpu_grid.to_vec();
                        let preview = Pattern::from_grid(&cells, &self.recipes, &self.items)
                            .map(|pattern| {
                                ItemStack::new(&self.items, pattern.output, pattern.output_count)
                            });
                        let cpu = self.tech.digital.cpus.get(&pos).cloned().unwrap_or_default();
                        let pattern_views: Vec<CpuPatternView> = cpu
                            .patterns
                            .iter()
                            .map(|pattern| {
                                let def = self.items.get(pattern.output);
                                CpuPatternView {
                                    name: def.map(|d| d.name.to_string()).unwrap_or_default(),
                                    output_count: pattern.output_count,
                                    color: def
                                        .map(|d| [d.color[0], d.color[1], d.color[2], 1.0])
                                        .unwrap_or([0.5, 0.5, 0.5, 1.0]),
                                }
                            })
                            .collect();
                        let status = self.digital_status_text(pos);
                        let detail = match &cpu.job {
                            None => "SEM TRABALHO".to_string(),
                            Some(job) if !job.missing.is_empty() && job.reserved.is_empty() => {
                                let names: Vec<String> = job
                                    .missing
                                    .iter()
                                    .map(|(item, n)| {
                                        format!(
                                            "{} X{}",
                                            self.items.get(*item).map(|d| nome_exibido(d.name)).unwrap_or("item"),
                                            n
                                        )
                                    })
                                    .collect();
                                format!("FALTA: {}", names.join(", "))
                            }
                            Some(job) => format!(
                                "CRAFTANDO {} - LOTES RESTANTES {}",
                                self.items.get(job.output).map(|d| nome_exibido(d.name)).unwrap_or("item"),
                                job.batches_left
                            ),
                        };
                        build_cpu_ui(
                            aspect,
                            &layout,
                            &grid_views,
                            self.slot_view(preview),
                            &pattern_views,
                            &status,
                            &detail,
                            &inventory_views,
                            self.cursor_stack.map(|s| self.slot_view(Some(s))),
                            self.mouse_ndc,
                        )
                    } else if self.ui_open && self.ender_chest_open.is_some() {
                        self.ender_chest_vertices()
                    } else if self.ui_open && self.horse_equipment_open.is_some() {
                        self.horse_equipment_vertices()
                    } else if self.ui_open && self.hopper_qa_open.is_some() {
                        self.hopper_qa_vertices()
                    } else if self.ui_open && self.shulker_box_open.is_some() {
                        self.shulker_box_vertices()
                    } else if self.ui_open && self.chest_open.is_some() {
                        let pos = self.chest_open.expect("conferido acima");
                        if let Some(view) = world_chest_view(&self.world,pos) {
                            let (layout,pack)=self.chest_layout_for(view.len()>27);
                            let mut chest_views=[SlotView::default();54];
                            for (out,stack) in chest_views.iter_mut().zip(view.slots(&self.chests)) {
                                *out=self.slot_view(stack);
                            }
                            let inventory_views=self.survival.inventory.slots.map(|s|self.slot_view(s));
                            let cursor=self.cursor_stack.map(|s|self.slot_view(Some(s)));
                            pack.and_then(|pack|crate::hud::build_java_chest_ui(
                                aspect,&layout,&chest_views,&inventory_views,cursor,self.mouse_ndc,pack,
                            )).unwrap_or_else(||build_chest_ui(
                                aspect,&layout,&chest_views,&inventory_views,cursor,self.mouse_ndc,
                            ))
                        } else { Vec::new() }
                    } else if self.ui_open && self.machine_open.is_some() {
                        let pos = self.machine_open.expect("conferido acima");
                        let layout = furnace_layout(aspect);
                        let inventory_views: [SlotView; 36] =
                            self.survival.inventory.slots.map(|s| self.slot_view(s));
                        let machine = self.tech.machines.get(&pos).copied();
                        let (input, fuel, output) = match machine {
                            Some(m) => (m.input, m.fuel, m.output),
                            None => (None, None, None),
                        };
                        let title = match machine {
                            Some(m) => format!(
                                "{} {} {}V",
                                m.kind.name().to_uppercase(),
                                m.tier.name().to_uppercase(),
                                m.tier.volts()
                            ),
                            None => "MAQUINA".to_string(),
                        };
                        build_machine_ui(
                            aspect,
                            &layout,
                            &inventory_views,
                            self.slot_view(input),
                            self.slot_view(fuel),
                            self.slot_view(output),
                            machine.map(|m| m.energy_fraction()).unwrap_or(0.0),
                            machine.map(|m| m.progress_fraction()).unwrap_or(0.0),
                            &title,
                            machine.map(|m| m.fuse_burned).unwrap_or(false),
                            self.cursor_stack.map(|s| self.slot_view(Some(s))),
                            self.mouse_ndc,
                        )
                    } else if self.ui_open && self.brewing_open.is_some() {
                        let pos = self.brewing_open.expect("conferido acima");
                        let (layout,pack) = self.brewing_layout_for();
                        let inventory_views: [SlotView; 36] =
                            self.survival.inventory.slots.map(|s| self.slot_view(s));
                        let state = self.brewing.get(&pos).copied().unwrap_or_default();
                        let ingredient=self.slot_view(state.ingredient);
                        let fuel=self.slot_view(state.fuel);
                        let bottles=state.bottles.map(|b|self.slot_view(b));
                        let cursor=self.cursor_stack.map(|s|self.slot_view(Some(s)));
                        pack.and_then(|pack|crate::hud::build_java_brewing_ui(
                            aspect,&layout,&inventory_views,ingredient,fuel,bottles,state.progress(),
                            state.brew_remaining,state.fuel_charges,cursor,self.mouse_ndc,pack,
                        )).unwrap_or_else(||{
                        let status = if state.brew_remaining > 0.0 {
                            format!("PREPARANDO... {:.0}S", state.brew_remaining.ceil())
                        } else if state.can_brew() {
                            "Preparando...".to_string()
                        } else if state.bottles.iter().all(|b| b.is_none()) {
                            "Coloque garrafas com água".to_string()
                        } else if state.ingredient.is_none() {
                            "Falta ingrediente (verruga primeiro)".to_string()
                        } else if state.fuel_charges == 0
                            && state.fuel.map(|f| f.item) != Some(ITEM_BLAZE_POWDER)
                        {
                            "Falta pó de blaze".to_string()
                        } else {
                            "Ingrediente não combina".to_string()
                        };
                        build_brewing_ui(
                            aspect,
                            &layout,
                            &inventory_views,
                            ingredient,fuel,bottles,state.progress(),state.fuel_charges,&status,cursor,self.mouse_ndc,
                        )
                        })
                    } else if self.ui_open && self.furnace_open.is_some() {
                        let pos = self.furnace_open.expect("conferido acima");
                        let kind=FurnaceKind::from_block(self.world.get_block(pos)).unwrap_or_default();
                        let (layout,pack)=self.furnace_layout_for(kind);
                        let inventory_views: [SlotView; 36] =
                            self.survival.inventory.slots.map(|s| self.slot_view(s));
                        let furnace = self.furnaces.get(&pos).copied().unwrap_or_default();
                        let input=self.slot_view(furnace.input);
                        let fuel=self.slot_view(furnace.fuel);
                        let output=self.slot_view(furnace.output);
                        let cursor=self.cursor_stack.map(|s|self.slot_view(Some(s)));
                        let (burn,cook)=(furnace.burn_fraction(),furnace.cook_fraction());
                        pack.and_then(|pack|crate::hud::build_java_furnace_ui(
                            aspect,&layout,&inventory_views,input,fuel,output,burn,cook,cursor,self.mouse_ndc,pack,kind,
                        )).unwrap_or_else(||build_furnace_ui(
                            aspect,&layout,&inventory_views,input,fuel,output,burn,cook,cursor,self.mouse_ndc,
                        ))
                    } else if self.creative_inventory_open() && self.creative_personal {
                        let layout=self.creative_personal_layout();
                        let inventory=self.survival.inventory.slots.map(|s|self.slot_view(s));
                        let equipment=std::array::from_fn(|i|self.slot_view(if i<4 {
                            self.survival.armor[i]
                        } else {
                            self.survival.offhand()
                        }));
                        crate::hud::build_creative_personal_tabbed_ui(
                            aspect,&layout,&inventory,&equipment,
                            self.cursor_stack.map(|s|self.slot_view(Some(s))),self.mouse_ndc,
                            crate::texpack::global(),
                            Some((self.creative_tab, &self.creative_tab_icons())),
                        )
                    } else if self.creative_inventory_open() {
                        let layout = creative_layout(aspect);
                        let filtered = self.creative_filtered();
                        self.creative_page =
                            creative_clamp_page(self.creative_page, filtered.len());
                        let range =
                            creative_page_range(self.creative_page, filtered.len());
                        let catalog_views: Vec<SlotView> = filtered[range.clone()]
                            .iter()
                            .map(|&offer| self.slot_view(offer.pick(None,&self.items,false)))
                            .collect();
                        let inventory_views: [SlotView; 36] =
                            self.survival.inventory.slots.map(|s| self.slot_view(s));
                        // Nome oficial do item sob o mouse na grade.
                        let hover_name = match creative_hit_test(&layout, self.mouse_ndc) {
                            Some(CreativeHit::Catalog(cell)) => filtered
                                .get(range.start + cell)
                                .and_then(|offer| offer.name(&self.items,&nome_exibido)),
                            Some(CreativeHit::Inventory(slot)) => self
                                .survival
                                .inventory
                                .slots
                                .get(slot)
                                .copied()
                                .flatten()
                                .and_then(|stack| self.items.get(stack.item))
                                .map(|def| nome_exibido(def.name).to_string()),
                            _ => None,
                        };
                        crate::hud::build_creative_tabbed_ui(
                            aspect,
                            &layout,
                            &catalog_views,
                            &inventory_views,
                            self.cursor_stack.map(|s| self.slot_view(Some(s))),
                            self.mouse_ndc,
                            &self.creative_search,
                            self.creative_search_focused,
                            self.creative_page,
                            creative_pages(filtered.len()),
                            hover_name.as_deref(), crate::texpack::global(),
                            Some((self.creative_tab, &self.creative_tab_icons())),
                        )
                    } else if self.ui_open {
                        let base=self.personal_inventory_base_layout();
                        let book=self.recipe_book_geometry(&base);
                        let layout=book.as_ref().map(|(layout,_)|layout).unwrap_or(&base);
                        let effect_panel=layout.panel;
                        let effect_personal=!layout.java_crafting;
                        let inventory_views: [SlotView; 36] =
                            self.survival.inventory.slots.map(|s| self.slot_view(s));
                        let craft_views: Vec<SlotView> =
                            self.craft_grid.cells.iter().map(|s| self.slot_view(*s)).collect();
                        let output = self.slot_view(
                            self.shulker_recipe_slots().map(|_| ItemStack::new(
                                &self.items,crate::item::ITEM_SHULKER_BOX,1
                            )).or_else(||self.craft_grid.preview(&self.recipes,&self.items)),
                        );
                        let cursor = self.cursor_stack.map(|s| self.slot_view(Some(s)));
                        let equipment = std::array::from_fn(|i| {
                            self.slot_view(if i < 4 { self.survival.armor[i] } else { self.survival.offhand() })
                        });
                        let covered=book.as_ref().is_some_and(|(_,b)|b.narrow && self.recipe_book.open);
                        let base_mouse=if covered { (-2.,-2.) } else { self.mouse_ndc };
                        let base_cursor=if covered { None } else { cursor };
                        let mut vertices=crate::hud::build_java_inventory_ui(
                            aspect, layout, &inventory_views, &craft_views, output,
                            &equipment, base_cursor, base_mouse,
                        ).unwrap_or_else(|| build_inventory_ui(
                            aspect, layout, &inventory_views, &craft_views, output, base_cursor, base_mouse,
                        ));
                        if let Some((_,book))=book {
                            if let Some(pack)=crate::texpack::global() {
                                let open=self.recipe_book.open;
                                if !open || !book.narrow {
                                    crate::hud::recipe_book::push_book_toggle(&mut vertices,&book,aspect,pack);
                                }
                                if open {
                                    use crate::hud::recipe_book::{push_book_panel, BOOK_PAGE_SIZE};
                                    self.refresh_recipe_book();
                                    let page=self.recipe_book.page;
                                    let pages=self.recipe_book.available.len().div_ceil(BOOK_PAGE_SIZE).max(1);
                                    let mut entries=[SlotView::default();BOOK_PAGE_SIZE];
                                    let mut ready=[false;BOOK_PAGE_SIZE];
                                    let start=page*BOOK_PAGE_SIZE;
                                    let end=(start+BOOK_PAGE_SIZE).min(self.recipe_book.available.len());
                                    for (slot,&i) in self.recipe_book.available[start..end].iter().enumerate() {
                                        let recipe=&self.recipes[i];
                                        entries[slot]=self.slot_view(Some(ItemStack::new(&self.items,recipe.output,
                                            recipe.output_count)));
                                        ready[slot]=self.recipe_book.craftable.contains(&i);
                                    }
                                    if crate::vanilla_data::global().is_some_and(|data|data.has_recipe_categories()) {
                                        use crate::item::{ITEM_BOOK,ITEM_PLANKS,ITEM_IRON_AXE,ITEM_REDSTONE,ITEM_STICK};
                                        let icons=[ITEM_BOOK,ITEM_PLANKS,ITEM_IRON_AXE,ITEM_REDSTONE,ITEM_STICK]
                                            .map(|id|self.slot_view(Some(ItemStack::new(&self.items,id,1))));
                                        crate::hud::recipe_book::push_book_tabs(&mut vertices,&book,aspect,pack,
                                            icons,self.recipe_book.category);
                                    }
                                    push_book_panel(&mut vertices,&book,aspect,pack,&entries[..end-start],
                                        page,pages,self.mouse_ndc,cursor,
                                        Some((&ready[..end-start],self.recipe_book.only_craftable)),
                                        &self.recipe_book.search,self.recipe_book.search_focused);
                                }
                            }
                        }
                        if !covered && effect_personal {
                            if let Some(ui)=crate::texpack::hud_sprites().filter(|s|s.effect_icons.iter().any(Option::is_some)) {
                                crate::hud::effect_overlay::push_inventory_effects(&mut vertices,effect_panel,aspect,
                                    &self.survival.effects,self.mouse_ndc,ui);
                            }
                        }
                        vertices
                    } else {
                        let mut hotbar: [SlotView; 9] = [SlotView::default(); 9];
                        for (i, slot) in hotbar.iter_mut().enumerate() {
                            *slot = self.slot_view(self.survival.inventory.slots[i]);
                            // Criativo com slot vazio mostra a paleta.
                            if slot.color.is_none() && self.survival.mode.is_creative() {
                                let c = self
                                    .world
                                    .registry
                                    .get(CREATIVE_PALETTES[self.palette_page][i])
                                    .face_color(1);
                                slot.color = Some([c[0], c[1], c[2], 0.55]);
                                slot.icon = IconKind::Block;
                                slot.accent = Some([c[0], c[1], c[2], 1.0]);
                            }
                        }
                        let mut hud = self.survival_hud_cache.build(
                            aspect,
                            self.survival.inventory.selected,
                            hotbar,
                            self.survival.health,
                            self.survival.hunger,
                            if self.breaking.target.is_some() {
                                Some(self.breaking.progress)
                            } else {
                                None
                            },
                            self.survival.mode.is_creative(),
                            self.survival.experience.fraction(),
                            self.survival.experience.level,
                            self.start.elapsed().as_secs_f32(),
                            self.survival.effects.has(EffectKind::Hunger),
                            self.survival.absorption(),
                            self.survival.armor_points(&self.items),
                            crate::hud::HeartStyle::for_effects(&self.survival.effects),
                            Some(&mut split_hotbar),
                        );
                        if let Some(stack) = self.survival.offhand() {
                            crate::hud::push_offhand_slot(
                                &mut hud, aspect, self.slot_view(Some(stack)),
                                self.shield.hand() == Some(crate::shield::ShieldHand::Off)
                                    && self.shield.is_blocking_in_hands(&self.survival),
                            );
                        }
                        // Bolhas de ar quando a cabeça está submersa.
                        if self.player.in_water
                            && !self.survival.mode.is_creative()
                        {
                            let air_points =
                                (self.survival.air_timer / 15.0 * 20.0).clamp(0.0, 20.0);
                            if air_points < 20.0 {
                                hud.extend(build_air_hud(aspect, air_points));
                            }
                        }
                        hud
                    };
                    if self.debug_open && self.screen == ShellScreen::Playing {
                        let info = self.debug_info();
                        self.debug_overlay.append(&mut hud, aspect, &info.lines());
                    } else {
                        self.debug_overlay.clear();
                    }
                    // Barra do chefe (wither em qualquer dimensão;
                    // dragão na final).
                    if self.screen == ShellScreen::Playing && !self.ui_open {
                        if let Some(boss) = &self.wither {
                            hud.extend(build_boss_bar(
                                aspect,
                                "CHEFE WITHER",
                                boss.health_fraction(),
                            ));
                        } else if self.world.dimension == Dimension::Final {
                            if let Some(boss) = &self.endgame.boss {
                                hud.extend(build_boss_bar(
                                    aspect,
                                    "DRAGAO DO VAZIO",
                                    boss.health_fraction(),
                                ));
                            }
                        }
                    }
                    // Efeitos ativos no HUD (detalhes no inventário Java) e
                    // barra do gole em andamento.
                    if self.screen == ShellScreen::Playing && !self.ui_open {
                        if let Some(sprites)=crate::texpack::hud_sprites().filter(|s|
                            s.effect_icons.iter().any(Option::is_some)) {
                            let blink_on=(self.start.elapsed().as_secs_f32()*2.) as i64%2==0;
                            hud.extend_from_slice(self.effect_overlay_cache.build(aspect,&self.survival.effects,blink_on,sprites));
                        } else if !self.survival.effects.is_empty() {
                            let views: Vec<EffectView> = self
                                .survival
                                .effects
                                .iter()
                                .map(|effect| EffectView {
                                    color: effect.kind.color(),
                                    amplifier: effect.amplifier,
                                    remaining_secs: effect.remaining,
                                    name: effect.kind.name(),
                                })
                                .collect();
                            if !views.is_empty() {
                                let blink_on =
                                    (self.start.elapsed().as_secs_f32() * 2.0) as i64 % 2 == 0;
                                hud.extend(build_effect_hud(aspect, &views, blink_on));
                            }
                        }
                        let use_progress = if self.bow_draw.is_drawing() {
                            Some((self.bow_draw.progress(), [0.98, 0.75, 0.42, 1.0]))
                        } else if self.eating.is_active() {
                            Some((self.eating.progress(), [0.90, 0.61, 0.27, 1.0]))
                        } else {
                            self.drink.map(|(_, item, remaining)| {
                                ((1.0 - remaining / if item==crate::item::ITEM_HONEY_BOTTLE{2.}else{DRINK_SECS}).clamp(0.0, 1.0), [0.72, 0.42, 0.98, 1.0])
                            })
                        };
                        if let Some((frac, color)) = use_progress {
                            let w = 0.22 / aspect;
                            crate::hud::push_rect(
                                &mut hud,
                                -w,
                                -0.62,
                                w,
                                -0.585,
                                [0.05, 0.05, 0.08, 0.85],
                            );
                            crate::hud::push_rect(
                                &mut hud,
                                -w,
                                -0.62,
                                -w + 2.0 * w * frac,
                                -0.585,
                                color,
                            );
                        }
                    }
                    if let Some(start)=self.recipe_notice {
                        let elapsed=start.elapsed().as_secs_f32();
                        if elapsed>=crate::hud::recipe_book::RECIPE_NOTICE_SECONDS {
                            self.recipe_notice=None;
                        } else if self.screen==ShellScreen::Playing {
                            crate::hud::recipe_book::push_recipe_notice(&mut hud,aspect,elapsed,
                                crate::texpack::global());
                        }
                    }
                    if self.screen==ShellScreen::Playing&&!self.advancement_toasts.is_empty(){
                        let (w,h)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));
                        self.advancement_toasts.draw(&mut hud,w,h,Instant::now(),crate::texpack::global());
                    }
                    let t_scene_middle = Instant::now();
                    let hud_ms = t_scene_middle.duration_since(t_hud).as_secs_f32() * 1000.0;
                    let time = self.start.elapsed().as_secs_f32();
                    // Edição entre o amb_tick e o desenho morre aqui,
                    // antes de qualquer partícula deste frame.
                    self.amb_drenar_mudancas();
                    let t_entities = Instant::now();
                    #[cfg(feature = "qa-entity-cull")]
                    let entities = {
                        // Usa o MVP real desta câmera e o limite da
                        // margem do shader: deslocamento 0.085 * 2.5.
                        let view = self.entity_view_for_frame(uniforms.mvp, uniforms.anim_params[0]);
                        self.take_entity_frame_with_view(time, view.as_ref())
                    };
                    #[cfg(not(feature = "qa-entity-cull"))]
                    let entities = self.take_entity_frame(time);
                    let t_scene_after = Instant::now();
                    // Céu de verdade (gradiente/sol/lua/estrelas/nuvens)
                    // só na dimensão principal; infernal/final mantêm a
                    // cor fixa da dimensão como fundo.
                    let sky_uniforms = if self.world.dimension == Dimension::Overworld && !underwater {
                        let forward = look_dir.normalized();
                        let right = forward
                            .cross(Vec3::new(0.0, 1.0, 0.0))
                            .normalized();
                        let up = right.cross(forward);
                        let (right,up,forward)=if self.in_title_background() {(right,up,forward)}
                            else {self.nausea_camera.sky_basis(right,up,forward,self.nausea_camera.interpolation(),
                                self.survival.effects.has(EffectKind::Nausea),1.0)};
                        let overcast = self.weather.darkness().clamp(0.0, 1.0);
                        let coverage = (settings.cloud_amount
                            + overcast * 0.45)
                            .clamp(0.0, 1.0);
                        let horizon = self.day.horizon_color();
                        let zenith = self.day.zenith_color();
                        let sun_c = self.day.sun_color();
                        let cloud_c = self.day.cloud_color();
                        let sun_vis =
                            (self.day.sun_elevation() * 4.0 + 0.35).clamp(0.0, 1.0)
                                * (1.0 - overcast * 0.85);
                        Some(SkyUniforms {
                            cam_right: [right.x, right.y, right.z, aspect],
                            cam_up: [
                                up.x,
                                up.y,
                                up.z,
                                (self.settings.fov_deg.to_radians() / 2.0).tan(),
                            ],
                            cam_forward: [forward.x, forward.y, forward.z, time],
                            sun_dir: [sun_dir.x, sun_dir.y, sun_dir.z, coverage],
                            horizon_color: [sky[0], sky[1], sky[2], sun_vis],
                            zenith_color: [
                                zenith[0] * (sky[0] / horizon[0].max(0.05)).min(1.2),
                                zenith[1] * (sky[1] / horizon[1].max(0.05)).min(1.2),
                                zenith[2] * (sky[2] / horizon[2].max(0.05)).min(1.2),
                                self.day.star_amount() * (1.0 - overcast),
                            ],
                            sun_color: [sun_c[0], sun_c[1], sun_c[2], 1.0],
                            cloud_color: [
                                cloud_c[0],
                                cloud_c[1],
                                cloud_c[2],
                                self.day.cloud_alpha(overcast),
                            ],
                            ambience: [
                                (self.amb_ms % crate::ambience::ANO_MS) as f32
                                    / crate::ambience::ANO_MS as f32,
                                self.amb_env.neblina,
                                self.amb_env.vento[0] * 0.12,
                                self.amb_env.vento[1] * 0.12,
                            ],
                        })
                    } else {
                        None
                    };
                    // Mão/item em primeira pessoa (só jogando, sem UI).
                    let (viewmodel_verts, viewmodel_uniforms) =
                        if self.screen == ShellScreen::Playing && !self.ui_open {
                            self.viewmodel_vertices(aspect, time)
                        } else {
                            (Vec::new(), uniforms)
                        };
                    let t_scene_end = Instant::now();
                    let entities_ms = t_scene_after.duration_since(t_entities).as_secs_f32() * 1000.0;
                    let scene_ms = (
                        scene_before
                        + t_entities.duration_since(t_scene_middle)
                        + t_scene_end.duration_since(t_scene_after)
                    ).as_secs_f32() * 1000.0;
                    let t_draw = Instant::now();
                    if let Some(gfx) = &mut self.gfx {
                        self.last_draw = gfx.draw(
                            &uniforms,
                            shadow_enabled,
                            shadow_redraw,
                            visible.as_ref().map(|rc| &**rc),
                            sky,
                            eye,
                            &hud,
                            split_hotbar.then_some((aspect, self.survival.inventory.selected)),
                            self.screen==ShellScreen::Playing && self.ui_open,
                            &entities,
                            sky_uniforms.as_ref(),
                            &viewmodel_verts,
                            &viewmodel_uniforms,
                        );
                        gfx.window.request_redraw();
                    }
                    let cpu_draw_ms = t_draw.elapsed().as_secs_f32() * 1000.0;
                    let t_recycle = Instant::now();
                    self.recycle_entity_frame(entities);
                    let entities_ms = entities_ms + t_recycle.elapsed().as_secs_f32() * 1000.0;
                    let cpu_sample = CpuStages {
                        update_ms: cpu_update_ms,
                        stream_ms: cpu_stream_ms,
                        hud_ms,
                        entities_ms,
                        scene_ms,
                        draw_ms: cpu_draw_ms,
                    };
                    self.cpu_stages.record(cpu_sample);
                    if self.terrain_probe.as_ref().is_some_and(|probe|probe.pending()) {
                        if let Some(gfx) = &self.gfx {
                            let stamp = terrain_probe::Stamp::capture(self,&self.last_draw,(gfx.config.width,gfx.config.height),gfx.config.present_mode);
                            let ready = self.screen == ShellScreen::Playing && self.grabbed && !self.ui_open && !self.debug_open
                                && gfx.shadow_resolution == 1280 && self.settings.preset == GraphicsPreset::Bonito && self.settings.radius == 6
                                && self.streamer.pending_count() == 0 && self.generation.in_flight() == 0
                                && self.mesh_queue.is_empty() && self.mesh_ready.is_empty()
                                && self.meshing.in_flight() == 0 && self.last_draw.quads_drawn > 0;
                            if let Some(summary) = self.terrain_probe.as_mut().unwrap().record(stamp,ready,dt*1000.,cpu_sample) {
                                match std::fs::write("resultado-atlas.txt", &summary) {
                                    Ok(()) => gfx.window.set_title("Medicao pronta: resultado-atlas.txt"),
                                    Err(err) => {
                                        crate::diag::error(&format!("resultado-atlas.txt: {err}"));
                                        gfx.window.set_title("Falha ao gravar resultado-atlas.txt");
                                    }
                                }
                                crate::diag::info(&summary);
                            }
                        }
                    }
                    #[cfg(feature = "experimental-mesh-sections-app")]
                    if let Some(mut probe)=self.mesh_ab_probe.take() {
                        probe.frame(self,f64::from(dt)*1000.,cpu_sample);
                        self.mesh_ab_probe=Some(probe);
                    }
                    // Carregamento: a tela já desenhou; agora executa
                    // abrir/criar mundo (ou volta da dimensão).
                    self.shell_after_draw();
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            if self.grabbed && self.screen == ShellScreen::Playing {
                let sens = 0.0025 * self.settings.sensitivity;
                let dy = if self.settings.invert_y { -dy } else { dy };
                self.player.yaw -= dx as f32 * sens;
                self.player.pitch = (self.player.pitch - dy as f32 * sens).clamp(-1.54, 1.54);
            }
        }
    }
}

/// Letra/dígito de uma tecla física, para o campo de nome da bigorna
/// (fonte bitmap sem acento: só A-Z, 0-9 e espaço).
fn key_char(code: KeyCode) -> Option<char> {
    use KeyCode::*;
    Some(match code {
        KeyA => 'A', KeyB => 'B', KeyC => 'C', KeyD => 'D', KeyE => 'E',
        KeyF => 'F', KeyG => 'G', KeyH => 'H', KeyI => 'I', KeyJ => 'J',
        KeyK => 'K', KeyL => 'L', KeyM => 'M', KeyN => 'N', KeyO => 'O',
        KeyP => 'P', KeyQ => 'Q', KeyR => 'R', KeyS => 'S', KeyT => 'T',
        KeyU => 'U', KeyV => 'V', KeyW => 'W', KeyX => 'X', KeyY => 'Y',
        KeyZ => 'Z',
        Digit0 => '0', Digit1 => '1', Digit2 => '2', Digit3 => '3',
        Digit4 => '4', Digit5 => '5', Digit6 => '6', Digit7 => '7',
        Digit8 => '8', Digit9 => '9',
        _ => return None,
    })
}

pub fn run() -> Result<(), String> {
    crate::diag::set_stage("event loop: criando");
    let event_loop = EventLoop::new().map_err(|e| format!("criar event loop: {e}"))?;
    event_loop.set_control_flow(ControlFlow::Poll);
    crate::diag::set_stage("app: construindo estado inicial (mundo, audio, casca)");
    let mut app = App::new();
    crate::diag::set_stage("event loop: rodando (janela deve abrir agora)");
    event_loop
        .run_app(&mut app)
        .map_err(|e| format!("rodar aplicacao: {e}"))?;
    if let Some(message) = app.startup_error.take() {
        return Err(message);
    }
    crate::diag::info("event loop encerrado sem erro de inicializacao");
    Ok(())
}

#[cfg(test)]
mod tests_mesh_stream_residency {
    use super::*;
    use crate::chunk::Chunk;
    use crate::streaming::STREAM_EST_FLOOR_MS;
    use std::time::Duration;

    const POS: ChunkPos = ChunkPos { x: 0, z: 0 };

    fn fixture() -> App {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.config.load_budget = 0; // nenhum resultado de geração não solicitado
        app.streamer = ChunkStreamer::new(StreamConfig { radius: 1, unload_margin: 1, load_budget: 0 });
        app.world = World::new(7);
        app.mesh_queue.clear();
        app.mesh_queued.clear();
        app.mesh_version.clear();
        app.mesh_ready.clear();
        activate(&mut app, false);
        app
    }

    fn activate(app: &mut App, new: bool) {
        app.player.pos = Vec3::new(8.0, 80.0, 8.0);
        let mut chunk = Chunk::new(POS);
        chunk.set(5, 81, 5, crate::block::STONE);
        if new {
            chunk.set(9, 81, 9, crate::block::GLOWSTONE);
        }
        app.world.insert_chunk(chunk);
        assert_eq!(app.streamer.prime(&mut app.world, POS, 0), vec![POS]);
        app.queue_mesh(POS);
    }

    fn depart_and_return(app: &mut App) {
        let epoch = app.stream_epoch;
        app.player.pos.x += 1024.0;
        app.plan_streaming();
        assert!(!app.streamer.is_active(POS));
        assert!(!app.world.contains_chunk(POS));
        assert!(!app.mesh_version.contains_key(&POS));
        activate(app, true);
        assert_eq!(app.stream_epoch, epoch, "mesmo mundo e dimensão");
    }

    fn drain_workers(app: &mut App) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.meshing.in_flight() > 0 {
            assert!(Instant::now() < deadline, "worker não devolveu malha");
            app.collect_mesh_results();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn submit(app: &mut App) -> usize {
        app.submit_snapshots(&mut FrameBudget::new([false, false, true], STREAM_EST_FLOOR_MS))
    }

    fn upload(app: &mut App) -> usize {
        app.upload_ready(&mut FrameBudget::new([false, true, false], STREAM_EST_FLOOR_MS))
    }

    #[test]
    fn mesh_stream_residency_descarta_resultado_velho_que_chega_na_volta() {
        let mut app = fixture();
        assert_eq!(submit(&mut app), 1);
        depart_and_return(&mut app);
        drain_workers(&mut app);
        assert!(app.mesh_ready.is_empty(), "worker da residência removida aceito");
        assert_eq!(submit(&mut app), 1);
        drain_workers(&mut app);
        assert_eq!(app.mesh_ready.front().unwrap().quad_count, 12);
        assert_eq!(upload(&mut app), 1);
    }

    #[test]
    fn mesh_stream_residency_descarta_upload_velho_que_estava_pronto() {
        let mut app = fixture();
        assert_eq!(submit(&mut app), 1);
        drain_workers(&mut app);
        assert_eq!(app.mesh_ready.front().unwrap().quad_count, 6);
        depart_and_return(&mut app);
        assert_eq!(upload(&mut app), 0, "enviou a geometria da residência removida");
        assert_eq!(submit(&mut app), 1);
        drain_workers(&mut app);
        assert_eq!(app.mesh_ready.front().unwrap().quad_count, 12);
        assert_eq!(upload(&mut app), 1);
    }

    #[test]
    fn mesh_stream_residency_backlog_nao_cresce_sem_slots_no_pool() {
        let mut app = fixture();
        // Sem chamar submit_snapshots: simula muitas mudanças de
        // residência enquanto o pool não oferece um slot.
        for _ in 0..128 {
            depart_and_return(&mut app);
        }
        assert_eq!(app.mesh_queued.len(), 1);
        assert_eq!(app.mesh_queue.len(), 1, "pedidos cancelados ocupam a fila");
        assert_eq!(submit(&mut app), 1);
        drain_workers(&mut app);
        assert_eq!(app.mesh_ready.front().unwrap().quad_count, 12);
    }

    #[test]
    fn mesh_stream_residency_poda_apenas_cancelados_preservando_ordem() {
        let mut app = fixture();
        let west = POS.offset(-1, 0);
        let east = POS.offset(1, 0);
        for pos in [west, east] {
            app.world.insert_chunk(Chunk::new(pos));
            assert_eq!(app.streamer.prime(&mut app.world, pos, 0), vec![pos]);
            app.queue_mesh(pos);
        }
        app.player.pos.x = 2.0 * 16.0 + 8.0;
        app.plan_streaming();
        assert!(!app.streamer.is_active(west));
        assert!(app.streamer.is_active(east));
        assert_eq!(app.mesh_queue.iter().copied().collect::<Vec<_>>(), vec![POS, east]);
        assert_eq!(app.mesh_queued, HashSet::from([POS, east]));
    }

    #[test]
    fn mesh_stream_residency_nao_submete_posicao_duplicada_na_fila() {
        let mut app = fixture();
        depart_and_return(&mut app); // o pedido inicial ainda estava na fila
        assert_eq!(submit(&mut app), 1);
        assert_eq!(submit(&mut app), 0, "pedido duplicado para a mesma versão");
        drain_workers(&mut app);
        assert_eq!(app.mesh_ready.len(), 1);
        assert_eq!(app.mesh_ready.front().unwrap().quad_count, 12);
    }
}

#[cfg(test)]
mod tests_agachar_uso_vanilla {
    use super::*;
    use crate::block::{door_block,AIR,FURNACE,STONE};

    const HIT: IVec3 = IVec3::new(8,81,8);
    const MOUNT: IVec3 = IVec3::new(8,81,9);
    fn focus(app:&mut App,id:BlockId) {
        app.close_ui();
        app.world=World::new(42);
        app.survival=SurvivalState::new();
        app.world.set_block_quiet(HIT+IVec3::new(0,-1,0),STONE);
        app.world.set_block_quiet(HIT,id);
        if door_info(id).is_some() {
            app.world.set_block_quiet(HIT+IVec3::new(0,1,0),door_block(true,false,1));
        }
        app.player=Player::new(Vec3::new(8.5,80.,11.5));
        let target=raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).unwrap();
        assert_eq!((target.block,target.place_pos()),(HIT,MOUNT));
    }
    fn did_use(app:&App,id:BlockId)->bool {
        if id==CHEST {app.chest_open==Some(HIT)}
        else if id==FURNACE {app.furnace_open==Some(HIT)}
        else { door_info(app.world.get_block(HIT)).is_some_and(|(_,open,_)|open) }
    }

    #[test]
    fn agachado_com_maos_vazias_usa_bau_forno_e_porta_no_clique_real() {
        let mut app=App::build(AudioEngine::silent_for_test);
        for id in [CHEST,FURNACE,door_block(false,false,1)] {
            focus(&mut app,id);
            app.keys.insert(KeyCode::ControlLeft);
            app.use_right(false);
            assert!(!did_use(&app,id),"segurar não reusa o bloco");
            app.use_right(true);
            assert!(did_use(&app,id),"mãos vazias não usaram {id:?} ao agachar");
            assert!(app.world.get_block(MOUNT).is_air(),"mãos vazias não colocam em Survival");
            if door_info(id).is_some() {
                assert_eq!(door_info(app.world.get_block(HIT+IVec3::new(0,1,0))),Some((true,true,1)));
            }
        }
    }

    #[test]
    fn control_com_bloco_e_mao_secundaria_preserva_gesto_de_construir() {
        let mut app=App::build(AudioEngine::silent_for_test);
        for id in [CHEST,FURNACE,door_block(false,false,1)] {
            focus(&mut app,id);
            app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,crate::item::ITEM_STONE,3));
            app.keys.insert(KeyCode::ControlRight);
            app.use_right(true);
            assert_eq!(app.world.get_block(MOUNT),STONE);
            assert_eq!(app.held_stack().unwrap().count,2);
            assert!(!did_use(&app,id));
            assert_eq!(app.world.get_block(HIT),id);

            focus(&mut app,id);
            let offhand=ItemStack::new(&app.items,crate::item::ITEM_STONE,2);
            app.survival.set_offhand(Some(offhand),&app.items).unwrap();
            app.use_right(true);
            assert_eq!(app.world.get_block(MOUNT),AIR);
            assert!(!did_use(&app,id));
            assert_eq!(app.survival.offhand(),Some(offhand));

            focus(&mut app,id);
            app.survival.mode=GameMode::Creative;
            app.use_right(true);
            assert_eq!(app.world.get_block(MOUNT),CREATIVE_PALETTES[app.palette_page][0]);
            assert!(!did_use(&app,id));
        }
    }

    #[test]
    fn shift_nao_agacha_e_control_com_vazias_aciona_botao_uma_vez() {
        let mut app=App::build(AudioEngine::silent_for_test);
        focus(&mut app,CHEST);
        app.keys.insert(KeyCode::ShiftLeft);
        let stone=ItemStack::new(&app.items,crate::item::ITEM_STONE,3);
        app.survival.inventory.slots[0]=Some(stone);
        app.use_right(true);
        assert_eq!(app.chest_open,Some(HIT));
        assert_eq!(app.held_stack(),Some(stone));
        assert_eq!(app.world.get_block(MOUNT),AIR);

        focus(&mut app,BUTTON_OFF);
        app.keys.clear();
        app.keys.insert(KeyCode::ControlLeft);
        app.use_right(true);
        assert_eq!(app.world.get_block(HIT),BUTTON_ON);
        app.redstone.tick(&mut app.world,0.25);
        app.use_right(false);
        app.use_right(true);
        assert_eq!(app.redstone.button_timers().get(&HIT),Some(&0.75));
        assert_eq!(app.world.get_block(MOUNT),AIR);
        app.redstone.tick(&mut app.world,0.75);
        assert_eq!(app.world.get_block(HIT),BUTTON_OFF);
    }


    #[test]
    fn gesto_da_manivela_tech_nao_entra_na_excecao_vanilla() {
        let mut app=App::build(AudioEngine::silent_for_test);
        focus(&mut app,HAND_CRANK);
        app.keys.insert(KeyCode::ControlRight);
        app.use_right(true);
        assert!(!app.tech.kinetic.nodes.contains_key(&HIT));
        assert_eq!(app.world.get_block(MOUNT),AIR);
        app.keys.clear();
        app.use_right(true);
        assert!(app.tech.kinetic.nodes.contains_key(&HIT));
        assert_eq!(app.world.get_block(MOUNT),AIR);
    }

}

#[cfg(test)]
mod tests_tocha_redstone {
    use super::*;
    use crate::block::{AIR,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON,REDSTONE_TORCH_ON,STONE};

    #[test]
    fn apoio_removido_dropa_uma_tocha_e_desliga_circuito_real() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(23);
        app.survival=SurvivalState::new();
        let floor=IVec3::new(8,100,8);
        let torch=floor+IVec3::new(0,1,0);
        let lamp=torch+IVec3::new(1,0,0);
        app.world.set_block(floor,STONE);
        app.world.set_block(torch,REDSTONE_TORCH_ON);
        app.world.set_block(lamp,REDSTONE_LAMP_OFF);
        app.redstone.notify(torch);
        app.redstone.tick(&mut app.world,0.05);
        assert_eq!(app.world.get_block(lamp),REDSTONE_LAMP_ON);
        app.world.set_block(floor,AIR);
        app.pop_unsupported(floor);
        app.pop_unsupported(floor);
        app.redstone.tick(&mut app.world,0.05);
        assert_eq!(app.world.get_block(torch),AIR);
        assert_eq!(app.world.get_block(lamp),REDSTONE_LAMP_OFF);
        let drops:Vec<_>=app.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_REDSTONE_TORCH).collect();
        assert_eq!(drops.len(),1);
        assert_eq!(drops[0].stack.count,1);
    }
}

#[cfg(test)]
mod tests_comparador_clique {
    use super::*;
    use crate::block::{comparator_block,comparator_state,repeater_block,repeater_state,STONE,FURNACE};
    const COMP: IVec3=IVec3::new(8,81,8);
    const REAR: IVec3=IVec3::new(7,81,8);
    const SIDE: IVec3=IVec3::new(8,81,7);
    const SIDE_REAR: IVec3=IVec3::new(8,81,6);
    const OUTPUT: IVec3=IVec3::new(9,81,8);
    fn focus(app:&mut App, rear_is_chest:bool) {
        app.world=World::new(67);
        app.redstone=Redstone::new();
        app.furnaces.clear();
        app.chests.clear();
        app.survival=SurvivalState::new();
        for (p,id) in [(COMP,comparator_block(2,false,0)),(REAR,if rear_is_chest{CHEST}else{FURNACE}),
            (SIDE,comparator_block(1,false,0)),(SIDE_REAR,FURNACE),(OUTPUT,repeater_block(2,2,false))]{
            app.world.set_block_quiet(p+IVec3::new(0,-1,0),STONE);
            app.world.set_block_quiet(p,id);
        }
        let mut furnace=FurnaceState::new();
        furnace.input=Some(ItemStack::new(&app.items,crate::item::ITEM_RAW_IRON,64));
        app.furnaces.insert(SIDE_REAR,furnace.clone());
        if rear_is_chest {
            let mut chest=ChestState::new();
            for slot in chest.slots.iter_mut().take(8) {
                *slot=Some(ItemStack::new(&app.items,crate::item::ITEM_STONE,64));
            }
            app.chests.insert(REAR,chest);
            app.redstone.notify_chest_inventory(&app.world,REAR);
        } else {
            app.furnaces.insert(REAR,furnace);
            app.redstone.notify_furnace_inventory(&app.world,REAR);
        }
        app.redstone.notify_furnace_inventory(&app.world,SIDE_REAR);
        step(app,12);
        app.player=Player::new(Vec3::new(8.5,80.,11.5));
        let hit=raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).unwrap();
        assert_eq!(hit.block,COMP);
        assert_eq!(comparator_state(app.world.get_block(COMP)).unwrap().output,5);
        assert!(out(app));
    }
    fn step(app:&mut App,n:usize){
        for _ in 0..n {
            app.redstone.tick_for_containers(&mut app.world,0.05,&app.furnaces,&app.chests,&app.items);
        }
    }
    fn out(app:&App)->bool { repeater_state(app.world.get_block(OUTPUT)).unwrap().powered }

    #[test]
    fn clique_real_muda_sinal_proprio_agora_e_repetidor_so_no_prazo() {
        let mut app=App::build(AudioEngine::silent_for_test);
        for rear_is_chest in [false,true] {
            focus(&mut app,rear_is_chest);
            app.use_right(true);
            let state=comparator_state(app.world.get_block(COMP)).unwrap();
            assert!(state.subtract);
            assert_eq!(state.output,0,"sinal próprio muda no clique");
            assert!(out(&app),"vizinho não pode ser instantâneo");
            app.redstone.tick_for_containers(&mut app.world,0.,&app.furnaces,&app.chests,&app.items);
            step(&mut app,3); assert!(out(&app));
            step(&mut app,1); assert!(!out(&app));
            app.use_right(true);
            let state=comparator_state(app.world.get_block(COMP)).unwrap();
            assert!(!state.subtract);
            assert_eq!(state.output,5);
            assert!(!out(&app));
        }
    }

    #[test]
    fn clique_preserva_sinal_igual_e_prazo_ja_agendado() {
        let mut app=App::build(AudioEngine::silent_for_test);
        focus(&mut app,false);
        let coal=ItemStack::new(&app.items,crate::item::ITEM_COAL,64);
        app.furnaces.get_mut(&REAR).unwrap().fuel=Some(coal);
        app.redstone.notify_furnace_inventory(&app.world,REAR);
        app.redstone.tick_for_containers(&mut app.world,0.,&app.furnaces,&app.chests,&app.items);
        step(&mut app,1);
        assert_eq!(app.redstone.pending(),1);
        app.use_right(true); // 10–5 continua 5: não precisa avisar vizinhos.
        let current=comparator_state(app.world.get_block(COMP)).unwrap();
        assert!(current.subtract);
        assert_eq!(current.output,5);
        assert_eq!(app.redstone.pending(),1,"prazo continua, sem aviso redundante");
        let iron=ItemStack::new(&app.items,crate::item::ITEM_IRON_INGOT,64);
        app.furnaces.get_mut(&REAR).unwrap().output=Some(iron);
        app.redstone.notify_furnace_inventory(&app.world,REAR);
        app.redstone.tick_for_containers(&mut app.world,0.,&app.furnaces,&app.chests,&app.items);
        assert_eq!(comparator_state(app.world.get_block(COMP)).unwrap().output,5);
        step(&mut app,1);
        assert_eq!(comparator_state(app.world.get_block(COMP)).unwrap().output,10,"vence no prazo original");
        assert!(out(&app));
    }
}

#[cfg(test)]
mod tests_mira_alcapao {
    use super::*;
    use crate::block::{trapdoor_block,trapdoor_info,AIR,STONE,WATER};
    const PANEL:IVec3=IVec3::new(8,81,8);
    const BEHIND:IVec3=IVec3::new(8,81,7);
    fn focus(app:&mut App,top:bool,open:bool,x:f32,y:f32,back:BlockId) {
        app.close_ui();
        app.world=World::new(67);
        app.survival=SurvivalState::new();
        app.keys.clear();
        app.world.set_block_quiet(PANEL+IVec3::new(0,-1,0),STONE);
        app.world.set_block_quiet(PANEL,trapdoor_block(top,open,3));
        app.world.set_block_quiet(BEHIND,back);
        app.player=Player::new(Vec3::new(x,y,11.5));
    }
    #[test]
    fn clique_real_no_vao_alcanca_bau_sem_mexer_no_alcapao() {
        let mut app=App::build(AudioEngine::silent_for_test);
        for (top,open) in [(false,false),(true,false),(false,true),(true,true)] {
            focus(&mut app,top,open,8.5,80.0,CHEST); // y do olho 81,62.
            app.use_right(true);
            assert_eq!(app.chest_open,Some(BEHIND));
            assert_eq!(trapdoor_info(app.world.get_block(PANEL)),Some((top,open,3)));
        }
    }
    #[test]
    fn clique_real_na_placa_material_aciona_so_alcapao() {
        let mut app=App::build(AudioEngine::silent_for_test);
        for (top,open,x,y) in [(false,false,8.5,79.5),(true,false,8.5,80.3),(false,true,8.1,80.0)] {
            focus(&mut app,top,open,x,y,CHEST);
            app.use_right(true);
            assert_eq!(app.chest_open,None);
            assert_eq!(trapdoor_info(app.world.get_block(PANEL)),Some((top,!open,3)));
        }
        focus(&mut app,false,false,8.5,80.0,AIR);
        app.use_right(true);
        assert_eq!(trapdoor_info(app.world.get_block(PANEL)),Some((false,false,3)));
    }

    #[test]
    fn normal_da_face_interna_coloca_no_voxel_certo_um_item() {
        let mut app=App::build(AudioEngine::silent_for_test);
        focus(&mut app,false,false,8.5,80.1,AIR);
        app.player.pos.z=8.5;
        app.player.pitch=-std::f32::consts::FRAC_PI_2;
        app.keys.insert(KeyCode::ControlLeft);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,crate::item::ITEM_STONE,2));
        app.use_right(true);
        assert_eq!(app.world.get_block(PANEL+IVec3::new(0,1,0)),STONE);
        assert_eq!(app.held_stack().unwrap().count,1);
        assert_eq!(trapdoor_info(app.world.get_block(PANEL)),Some((false,false,3)));
    }
    #[test]
    fn alvo_de_rachadura_usa_mesma_selecao_e_balde_mantem_mira_legada() {
        let mut app=App::build(AudioEngine::silent_for_test);
        focus(&mut app,false,false,8.5,80.0,CHEST);
        app.grabbed=true;
        app.mouse_left=true;
        app.break_tick(0.05);
        assert_eq!(app.breaking.target,Some(BEHIND));
        assert!(app.breaking.progress>0.);
        app.mouse_left=false;

        focus(&mut app,false,false,8.5,80.0,STONE);
        app.keys.insert(KeyCode::ControlLeft);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_WATER_BUCKET,1));
        app.use_right(true);
        assert_eq!(app.world.get_block(PANEL+IVec3::new(0,0,1)),WATER);
        assert_eq!(trapdoor_info(app.world.get_block(PANEL)),Some((false,false,3)));
    }
}

#[cfg(test)]
mod tests_craft_shift {
    use super::*;
    use crate::item::{ItemId,ITEM_CAKE,ITEM_EGG,ITEM_LOG,ITEM_MILK_BUCKET,ITEM_PLANKS,ITEM_STONE,ITEM_SUGAR,ITEM_WHEAT};

    fn slot(app:&App,item:ItemId,n:u8)->Option<ItemStack> {Some(ItemStack::new(&app.items,item,n))}
    fn drops(app:&App,item:ItemId)->u32 {
        app.drops.iter().filter(|d|d.stack.item==item).map(|d|u32::from(d.stack.count)).sum()
    }
    fn crafting(app:&mut App,width:usize,shift:bool) {
        app.open_ui(width,width);
        app.survival=SurvivalState::new();
        app.drops.clear();
        app.keys.clear();
        if shift {app.keys.insert(KeyCode::ShiftLeft);}
        let (x0,y0,x1,y1)=inventory_layout(16./9.,width,width).output;
        app.mouse_ndc=((x0+x1)/2.,(y0+y1)/2.);
    }
    #[test]
    fn shift_esquerdo_lote_e_sobra_parcial_sem_repetir_na_bancada_ou_grade_pessoal(){
        let mut app=App::build(AudioEngine::silent_for_test);
        for width in [2,3] {
            crafting(&mut app,width,true);
            let filler=slot(&app,ITEM_STONE,64); app.survival.inventory.slots.fill(filler);
            app.survival.inventory.slots[0]=slot(&app,ITEM_PLANKS,59);
            app.cursor_stack=slot(&app,ITEM_STONE,1);
            app.craft_grid.cells[0]=slot(&app,ITEM_LOG,3);
            app.ui_click(false);
            assert_eq!(app.survival.inventory.count_item(ITEM_PLANKS),64);
            assert_eq!(drops(&app,ITEM_PLANKS),3,"dois lotes de 4: 5 no inventário e 3 no chão");
            assert_eq!(app.craft_grid.cells[0],slot(&app,ITEM_LOG,1));
            assert_eq!(app.cursor_stack,slot(&app,ITEM_STONE,1));
            app.ui_click(false);
            assert_eq!(drops(&app,ITEM_PLANKS),3);
            assert_eq!(app.craft_grid.cells[0],slot(&app,ITEM_LOG,1));
        }
    }

    #[test]
    fn shift_esquerdo_bolo_preserva_tres_baldes_com_um_slot_e_nao_consume_cheio(){
        let mut app=App::build(AudioEngine::silent_for_test);
        crafting(&mut app,3,true);
        let filler=slot(&app,ITEM_STONE,64); app.survival.inventory.slots.fill(filler);
        for (i,id) in [ITEM_MILK_BUCKET,ITEM_MILK_BUCKET,ITEM_MILK_BUCKET,
            ITEM_SUGAR,ITEM_EGG,ITEM_SUGAR,ITEM_WHEAT,ITEM_WHEAT,ITEM_WHEAT].into_iter().enumerate() {
            app.craft_grid.cells[i]=slot(&app,id,1);
        }
        let before=app.craft_grid.clone();
        app.ui_click(false);
        assert_eq!(app.craft_grid,before);
        assert!(app.cursor_stack.is_none());
        assert!(app.drops.is_empty());
        app.survival.inventory.slots[35]=None;
        app.ui_click(false);
        assert_eq!(app.survival.inventory.count_item(ITEM_CAKE),1);
        assert_eq!(app.craft_grid.cells[..3],[slot(&app,ITEM_BUCKET,1);3]);
        assert!(app.craft_grid.cells[3..].iter().all(Option::is_none));
        assert!(app.cursor_stack.is_none());
        app.close_ui();
        app.close_ui();
        assert_eq!(drops(&app,ITEM_BUCKET),3);
        assert_eq!(drops(&app,ITEM_CAKE),0);
        assert_eq!(app.survival.inventory.count_item(ITEM_CAKE),1);
    }

    #[test]
    fn um_espaco_parcial_so_um_lote_e_cliques_sem_shift_inalterados(){
        let mut app=App::build(AudioEngine::silent_for_test);
        crafting(&mut app,2,true);
        let filler=slot(&app,ITEM_STONE,64); app.survival.inventory.slots.fill(filler);
        app.survival.inventory.slots[0]=slot(&app,ITEM_PLANKS,63);
        app.craft_grid.cells[0]=slot(&app,ITEM_LOG,3);
        app.ui_click(false);
        assert_eq!(app.survival.inventory.count_item(ITEM_PLANKS),64);
        assert_eq!(drops(&app,ITEM_PLANKS),3);
        assert_eq!(app.craft_grid.cells[0],slot(&app,ITEM_LOG,2));

        app.keys.clear();
        app.survival.inventory.slots[0]=slot(&app,ITEM_PLANKS,63);
        app.ui_click(true); // legado: direito só fabrica se cabe lote inteiro.
        assert_eq!(app.survival.inventory.count_item(ITEM_PLANKS),63);
        assert_eq!(drops(&app,ITEM_PLANKS),3);
        assert_eq!(app.craft_grid.cells[0],slot(&app,ITEM_LOG,2));
        app.ui_click(false); // esquerdo comum continua enviando para o cursor.
        assert_eq!(app.cursor_stack,slot(&app,ITEM_PLANKS,4));
        assert_eq!(app.craft_grid.cells[0],slot(&app,ITEM_LOG,1));

        crafting(&mut app,2,true);
        app.craft_grid.cells[0]=slot(&app,ITEM_LOG,5);
        app.ui_click(false);
        assert_eq!(app.survival.inventory.count_item(ITEM_PLANKS),20);
        assert!(app.craft_grid.cells.iter().all(Option::is_none));
        assert!(app.cursor_stack.is_none());
        assert!(app.drops.is_empty());
    }

}

#[cfg(test)]
mod tests_forno_shift {
    use super::*;
    use crate::block::{FURNACE, SMOKER};
    use crate::item::{ItemId,ITEM_COAL,ITEM_IRON_INGOT,ITEM_COOKED_PORK,ITEM_STONE};
    const POS:IVec3=IVec3::new(8,81,8);
    fn slot(app:&App,id:ItemId,count:u8)->Option<ItemStack> {Some(ItemStack::new(&app.items,id,count))}
    fn click(app:&mut App,output:bool,right:bool) {
        let layout=furnace_layout(16./9.);
        let (x0,y0,x1,y1)=if output{layout.output}else{layout.fuel};
        app.mouse_ndc=((x0+x1)/2.,(y0+y1)/2.);
        app.ui_click(right);
    }
    fn focus(app:&mut App,block:BlockId,out:ItemId) {
        app.close_ui();
        app.world=World::new(11);
        app.world.set_block_quiet(POS,block);
        app.survival=SurvivalState::new();
        app.furnaces.clear();
        app.orbs.clear();
        app.drops.clear();
        let filler=slot(app,ITEM_STONE,64);
        app.survival.inventory.slots.fill(filler);
        let mut state=FurnaceState::new();
        state.output=slot(app,out,5);
        state.fuel=slot(app,ITEM_COAL,4);
        state.xp_pending=3.;
        state.burn_remaining=20.;
        state.burn_total=80.;
        app.furnaces.insert(POS,state);
        app.open_furnace(POS);
        app.keys.insert(KeyCode::ShiftLeft);
    }
    #[test]
    fn chama_da_fornalha_e_defumador_invalida_so_nas_transicoes() {
        use crate::save::{PlayerSave, SaveExtras};
        use crate::item::{ITEM_RAW_IRON, ITEM_RAW_PORK};
        let mut app = App::build(AudioEngine::silent_for_test);
        let step = |app: &mut App| {
            app.tick_regular_furnaces(FURNACE_STEP_SECS / 2.0);
            app.tick_regular_furnaces(FURNACE_STEP_SECS / 2.0);
        };
        let cp = ChunkPos::from_world(POS.x, POS.z);
        for (block, raw) in [(FURNACE, ITEM_RAW_IRON), (SMOKER, ITEM_RAW_PORK)] {
            assert!(app.streamer.is_active(cp));
            app.world.set_block_quiet(POS, block);
            app.furnace_clock.reset();
            let mut state = FurnaceState::new();
            state.input = slot(&app, raw, 1);
            state.fuel = slot(&app, ITEM_COAL, 1);
            app.furnaces.insert(POS, state);
            let seq = app.mesh_version.get(&cp).copied().unwrap_or(0);
            step(&mut app);
            assert!(app.furnaces[&POS].is_burning());
            assert_eq!(app.world.lit_furnace_cells(cp), &[[8,81,8]]);
            let lit_seq = app.mesh_version[&cp];
            assert!(lit_seq > seq);
            step(&mut app);
            assert_eq!(app.mesh_version[&cp], lit_seq, "chama constante sem remesh");
            let path = std::env::temp_dir().join(format!("techcraft-forno-lit-{}-{}.dvxl",
                std::process::id(), block.0));
            let old = app.furnaces[&POS];
            let extras = SaveExtras {
                furnaces: &app.furnaces, chests: &app.chests, button_timers: &HashMap::new(),
                enchanting: &app.enchanting, anvils: &app.anvils, tech: None, village: None,
                endgame: None, structures: None, brewing: None, wither: None, beacons: None,
            };
            let player = PlayerSave::new(app.player.pos, app.player.yaw, app.player.pitch,
                app.spawn, app.survival.clone());
            std::fs::write(&path, crate::save::game_to_bytes_dimensions(
                app.base_seed, &app.world, Some(&player), &extras, &[],
            )).unwrap();
            let mut reopened = App::build(AudioEngine::silent_for_test);
            let loaded = reopened.load_save_in_preview_scope(&path, None);
            std::fs::remove_file(&path).unwrap();
            loaded.unwrap();
            assert_eq!(reopened.furnaces[&POS].inventory_slots(), old.inventory_slots());
            assert_eq!(reopened.furnaces[&POS].burn_remaining, old.burn_remaining);
            assert_eq!(reopened.world.lit_furnace_cells(cp), &[[8,81,8]]);
            reopened.world.set_block_quiet(POS, crate::block::AIR);
            reopened.world.set_block_quiet(POS, block);
            assert!(reopened.world.lit_furnace_cells(cp).is_empty(), "não herda chama ao recolocar");
            app.furnaces.get_mut(&POS).unwrap().burn_remaining = FURNACE_STEP_SECS;
            step(&mut app);
            assert!(!app.furnaces[&POS].is_burning());
            assert!(app.world.lit_furnace_cells(cp).is_empty());
            assert!(app.mesh_version[&cp] > lit_seq);
        }
    }

    fn xp(app:&App)->u32 {app.orbs.iter().map(|o|o.amount).sum()}
    #[test]
    fn shift_saida_cheia_nao_claim_e_parcial_preserva_sobra_e_paga_uma_vez(){
        let mut app=App::build(AudioEngine::silent_for_test);
        for (block,out) in [(FURNACE,ITEM_IRON_INGOT),(SMOKER,ITEM_COOKED_PORK)] {
            focus(&mut app,block,out);
            click(&mut app,true,false);
            assert_eq!(app.furnaces[&POS].output,slot(&app,out,5));
            assert_eq!(app.furnaces[&POS].xp_pending,3.);
            assert!(app.cursor_stack.is_none());
            assert_eq!(xp(&app),0);
            app.survival.inventory.slots[2]=slot(&app,out,63);
            app.cursor_stack=slot(&app,ITEM_STONE,1);
            click(&mut app,true,false);
            assert_eq!(app.survival.inventory.slots[2],slot(&app,out,64));
            assert_eq!(app.furnaces[&POS].output,slot(&app,out,4));
            assert_eq!(app.cursor_stack,slot(&app,ITEM_STONE,1));
            assert_eq!(xp(&app),3);
            assert_eq!(app.furnaces[&POS].xp_pending,0.);
            app.survival.inventory.slots[3]=None;
            click(&mut app,true,false);
            assert_eq!(app.survival.inventory.count_item(out),68);
            assert!(app.furnaces[&POS].output.is_none());
            assert_eq!(xp(&app),3);
            assert!(app.drops.is_empty());
        }
    }
    #[test]
    fn shift_combustivel_move_so_o_que_cabe_sem_xp_e_preserva_queima(){
        let mut app=App::build(AudioEngine::silent_for_test);
        for (block,out) in [(FURNACE,ITEM_IRON_INGOT),(SMOKER,ITEM_COOKED_PORK)] {
            focus(&mut app,block,out);
            app.survival.inventory.slots[3]=slot(&app,ITEM_COAL,62);
            click(&mut app,false,false);
            assert_eq!(app.survival.inventory.slots[3],slot(&app,ITEM_COAL,64));
            assert_eq!(app.furnaces[&POS].fuel,slot(&app,ITEM_COAL,2));
            assert_eq!(app.furnaces[&POS].xp_pending,3.);
            assert_eq!(app.furnaces[&POS].burn_remaining,20.);
            assert_eq!(app.furnaces[&POS].burn_total,80.);
            assert_eq!(xp(&app),0);
            assert!(app.cursor_stack.is_none());
            assert!(app.drops.is_empty());
        }
    }

    #[test]
    fn combustivel_balde_e_entrada_respeitam_pilha_sem_pagar_xp(){
        let mut app=App::build(AudioEngine::silent_for_test);
        for (block,out,raw) in [(FURNACE,ITEM_IRON_INGOT,crate::item::ITEM_RAW_IRON),
            (SMOKER,ITEM_COOKED_PORK,crate::item::ITEM_RAW_PORK)] {
            focus(&mut app,block,out);
            let buckets=slot(&app,ITEM_BUCKET,1);
            let ingredients=slot(&app,raw,3);
            let state=app.furnaces.get_mut(&POS).unwrap();
            state.fuel=buckets;
            state.input=ingredients;
            app.survival.inventory.slots[1]=None;
            app.survival.inventory.slots[2]=slot(&app,raw,63);
            app.cursor_stack=slot(&app,ITEM_STONE,1);
            click(&mut app,false,true);
            assert!(app.furnaces[&POS].fuel.is_none());
            assert_eq!(app.survival.inventory.count_item(ITEM_BUCKET),1);
            let (x0,y0,x1,y1)=furnace_layout(16./9.).input;
            app.mouse_ndc=((x0+x1)/2.,(y0+y1)/2.);
            app.ui_click(false);
            assert_eq!(app.survival.inventory.slots[2],slot(&app,raw,64));
            assert_eq!(app.furnaces[&POS].input,slot(&app,raw,2));
            assert_eq!(app.cursor_stack,slot(&app,ITEM_STONE,1));
            assert_eq!(app.furnaces[&POS].xp_pending,3.);
            assert_eq!(xp(&app),0);
            assert!(app.drops.is_empty());
        }
    }

    #[test]
    fn comparador_recebe_uma_mutacao_real_mas_nao_clique_bloqueado(){
        use crate::block::{comparator_block,comparator_state};
        let mut app=App::build(AudioEngine::silent_for_test);
        for (block,out) in [(FURNACE,ITEM_IRON_INGOT),(SMOKER,ITEM_COOKED_PORK)] {
            focus(&mut app,block,out);
            app.redstone=Redstone::new();
            let output=slot(&app,out,14);
            let state=app.furnaces.get_mut(&POS).unwrap();
            state.output=output;
            state.fuel=None;
            let meter=POS+IVec3::new(1,0,0);
            app.world.set_block_quiet(meter,comparator_block(2,false,0));
            app.redstone.notify_furnace_inventory(&app.world,POS);
            fn step(app:&mut App,dt:f32) {
                app.redstone.tick_for_containers(&mut app.world,dt,&app.furnaces,&app.chests,&app.items);
            }
            step(&mut app,0.);
            step(&mut app,0.1);
            assert_eq!(comparator_state(app.world.get_block(meter)).unwrap().output,2);
            assert_eq!(app.redstone.pending(),0);
            click(&mut app,true,false);
            assert_eq!(app.redstone.pending(),0,"clique sem espaço não notifica");
            app.survival.inventory.slots[2]=slot(&app,out,63);
            click(&mut app,true,false);
            assert_eq!(app.redstone.pending(),1);
            step(&mut app,0.);
            step(&mut app,0.05);
            assert_eq!(comparator_state(app.world.get_block(meter)).unwrap().output,2);
            step(&mut app,0.05);
            assert_eq!(comparator_state(app.world.get_block(meter)).unwrap().output,1);
            assert_eq!(app.redstone.pending(),0,"convergiu sem novo ciclo");
        }
    }

    #[test]
    fn sem_shift_saida_e_combustivel_continuam_no_cursor(){
        let mut app=App::build(AudioEngine::silent_for_test);
        focus(&mut app,FURNACE,ITEM_IRON_INGOT);
        app.keys.clear();
        click(&mut app,true,true);
        assert_eq!(app.cursor_stack,slot(&app,ITEM_IRON_INGOT,3));
        assert_eq!(app.furnaces[&POS].output,slot(&app,ITEM_IRON_INGOT,2));
        assert_eq!(xp(&app),3);
        app.cursor_stack=None;
        click(&mut app,false,false);
        assert_eq!(app.cursor_stack,slot(&app,ITEM_COAL,4));
        assert!(app.furnaces[&POS].fuel.is_none());
        assert_eq!(xp(&app),3);
    }

}

#[cfg(test)]
mod tests_travessia_portal_real {
    use super::*;

    #[test]
    fn sobrevivencia_atravessa_sai_e_volta_ao_portal_com_inventario() {
        use crate::block::{AIR, STONE};
        use crate::dimension::{create_portal, player_in_portal, portal_frame_at};
        use crate::item::{ITEM_IRON_INGOT, ITEM_TORCH};
        let mut app=App::build(AudioEngine::silent_for_test);
        app.base_seed=91;
        app.world=World::new(91);
        app.inactive.clear();
        let source=create_portal(&mut app.world,Vec3::new(8.5,152.,8.5));
        for x in source.min.x-3..=source.min.x+5 {
            for z in source.min.z-4..=source.min.z+4 {
                if z == source.min.z { continue; }
                app.world.set_block_quiet(IVec3::new(x,source.min.y-1,z),STONE);
                for dy in 0..=3 {app.world.set_block_quiet(IVec3::new(x,source.min.y+dy,z),AIR);}
            }
        }
        app.player=Player::new(source.center());
        app.survival=SurvivalState::new();
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_IRON_INGOT,7));
        app.survival.set_offhand(Some(ItemStack::new(&app.items,ITEM_TORCH,4)),&app.items).unwrap();
        let slots=app.survival.inventory.slots.clone();
        let off=app.survival.offhand();
        app.screen=ShellScreen::Playing;
        for _ in 0..79 {
            app.update(0.05);
            assert_eq!(app.world.dimension,Dimension::Overworld);
        }
        app.update(0.05);
        assert_eq!(app.world.dimension,Dimension::Infernal);
        assert_eq!(app.screen,ShellScreen::Loading);
        assert_eq!(app.player.vel,Vec3::ZERO);
        assert_eq!(app.survival.inventory.slots,slots);
        assert_eq!(app.survival.offhand(),off);
        let landing=app.player.pos;
        assert!(player_in_portal(&app.world,landing));
        assert!(app.world.is_solid(landing.block_pos()+IVec3::new(0,-1,0)));
        for _ in 0..5 { app.shell_after_draw(); }
        assert_eq!(app.screen,ShellScreen::Playing);
        for _ in 0..85 { app.update(0.05); }
        assert!(app.portal_travel.needs_exit);
        assert_eq!(app.world.dimension,Dimension::Infernal);
        assert!(!app.player.in_lava);

        // Escolha a saída por um dos lados conforme os blocos realmente vistos.
        let can_exit=|dz| [2,3].into_iter().all(|step| {
            let p=landing.block_pos()+IVec3::new(0,0,dz*step);
            app.world.get_block(p).is_air()
                && app.world.get_block(p+IVec3::new(0,1,0)).is_air()
                && app.world.is_solid(p+IVec3::new(0,-1,0))
                && (-1..=1).all(|dy| [(-1,0),(1,0),(0,-1),(0,1)].into_iter().all(|(dx,dz)| {
                    !crate::block::is_lava(app.world.get_block(p+IVec3::new(dx,dy,dz)))
                }))
        });
        let (out,back)=if can_exit(-1) {(KeyCode::KeyW, KeyCode::KeyS)}
            else if can_exit(1) {(KeyCode::KeyS,KeyCode::KeyW)}
            else {panic!("Nether seed 91 chegou em {landing:?}: os dois lados terminam no teto sólido após a plataforma");};
        app.keys.insert(out);
        let mut exited=false;
        let mut walked=0;
        for _ in 0..40 {
            app.update(0.05);
            assert!(!app.player.in_lava);
            exited |= !app.portal_travel.needs_exit;
            walked+=1;
            if (app.player.pos.z-landing.z).abs()>=3.2 {break;}
        }
        app.keys.clear();
        assert!(exited);
        assert!((app.player.pos.z-landing.z).abs()>=3.2);
        app.keys.insert(back);
        for _ in 0..walked+4 {
            app.update(0.05);
            if player_in_portal(&app.world,app.player.pos) {break;}
        }
        app.keys.clear();
        assert!(player_in_portal(&app.world,app.player.pos));
        for _ in 0..80 {
            if app.world.dimension==Dimension::Overworld {break;}
            app.update(0.05);
        }
        assert_eq!(app.world.dimension,Dimension::Overworld);
        assert_eq!(app.survival.inventory.slots,slots);
        assert_eq!(app.survival.offhand(),off);
        assert_eq!(app.player.pos,source.center());
        assert!(portal_frame_at(&app.world,app.player.pos.block_pos()).is_some());
        eprintln!("ida {:?}, retorno {:?}; inventário/mão secundária intactos",landing,app.player.pos);
    }
}


#[cfg(test)]
mod tests_gerador_blaze_real {
    use super::*;
    use crate::endgame::blaze_spawner_positions;

    #[test]
    fn app_so_ativa_gerador_se_jogador_vivo_no_frame_da_morte() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.world = World::new_dimension(91, Dimension::Infernal);
        let center = infernal_fortress_center(app.world.seed);
        let spawner = blaze_spawner_positions(center)[1];
        app.world.generate_area(ChunkPos::from_world(center.x, center.z), 1);
        let feet = Vec3::new(spawner.x as f32 - 1.5, spawner.y as f32 - 1., spawner.z as f32 + 0.5);
        app.settings.difficulty = crate::shell::Difficulty::Normal;
        let cap = app.settings.difficulty.hostile_cap();
        let rng = (1..128).find(|&seed| {
            Spawner::new(seed).tick_difficulty(&app.world, &[], feet, 0., 1., cap)
                .is_some_and(|m| m.kind == MobKind::Blaze)
        }).expect("um caso determinístico em que a primeira tentativa gera");
        for alive in [true, false] {
            app.mobs.clear();
            app.screen = ShellScreen::Playing;
            app.survival = SurvivalState::new();
            if !alive { app.survival.health = 0.; }
            app.player = Player::new(feet);
            app.spawner = Spawner::new(rng);
            assert!(app.spawner.tick_difficulty(&app.world, &[], feet, 0., 0.95, cap).is_none());
            app.update(0.06);
            let blaze = app.mobs.iter().find(|m| m.kind == MobKind::Blaze);
            assert_eq!(blaze.is_some(), alive);
            if let Some(blaze) = blaze { assert_eq!(blaze.pos.block_pos().x, spawner.x); }
            else { assert_eq!(app.screen, ShellScreen::Death); }
        }
    }
}

#[cfg(test)]
mod tests_entrada_end_real {
    use super::*;
    use crate::block::{FINAL_FRAME, FINAL_FRAME_EYE, FINAL_PORTAL, OBSIDIAN, VOID_STONE};
    use crate::endgame::{
        final_frame_positions, final_portal_cells, final_portal_eye_count, stronghold_centers,
    };

    const SEED: u64 = 91;

    fn center_of(p: IVec3) -> Vec3 {
        Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5)
    }
    fn aim(p: &mut Player, target: Vec3) {
        let d = target - p.eye();
        p.yaw = (-d.x).atan2(-d.z);
        p.pitch = d.y.atan2((d.x * d.x + d.z * d.z).sqrt());
    }

    #[test]
    fn clica_todos_os_olhos_na_fortaleza_natural_e_passa_sem_cair_na_lava() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.base_seed = SEED;
        app.world = World::new(SEED);
        app.inactive.clear();
        app.survival = SurvivalState::new();
        app.screen = ShellScreen::Playing;

        let c = stronghold_centers(SEED)[0];
        app.world.generate_area(ChunkPos::from_world(c.x, c.z), 1);
        let rims = final_frame_positions(c);
        let prefilled = final_portal_eye_count(&app.world, c);
        assert!((1..=4).contains(&prefilled));
        let eyes = (12 - prefilled) as u8;
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_EYE_OF_ENDER, eyes));
        app.survival.inventory.slots[1] =
            Some(ItemStack::new(&app.items, crate::item::ITEM_IRON_INGOT, 7));
        let mut inserted = 0usize;
        for p in rims {
            if app.world.get_block(p) == FINAL_FRAME_EYE {
                continue;
            }
            assert_eq!(app.world.get_block(p), FINAL_FRAME);
            let far = if p.x.abs_diff(c.x) == 2 {
                IVec3::new((p.x - c.x).signum(), 0, 0)
            } else {
                IVec3::new(0, 0, (p.z - c.z).signum())
            };
            app.player = Player::new(Vec3::new(
                (p.x + far.x) as f32 + 0.5,
                c.y as f32 + 1.,
                (p.z + far.z) as f32 + 0.5,
            ));
            aim(&mut app.player, center_of(p));
            assert_eq!(
                raycast(&app.world, app.player.eye(), app.player.look_dir(), 6.)
                    .unwrap()
                    .block,
                p
            );
            app.use_right(true);
            inserted += 1;
            assert_eq!(final_portal_eye_count(&app.world, c), prefilled + inserted);
            assert_eq!(
                app.survival.inventory.count_item(ITEM_EYE_OF_ENDER),
                u32::from(eyes) - inserted as u32
            );
            assert!(!app
                .endgame
                .projectiles
                .iter()
                .any(|p| p.kind == ProjectileKind::Eye));
            let active = final_portal_cells(c)
                .into_iter()
                .filter(|&p| app.world.get_block(p) == FINAL_PORTAL)
                .count();
            assert_eq!(active, if inserted == eyes as usize { 9 } else { 0 });
        }
        assert_eq!(inserted, eyes as usize);
        let portal = Vec3::new(c.x as f32 + 0.5, c.y as f32 + 2.8125, c.z as f32 - 1.5);
        app.player = Player::new(portal); // em cima da moldura norte, antes de entrar
        app.fall_peak_y = portal.y; // como ao abrir normalmente a posição de teste
        app.player.yaw = std::f32::consts::PI; // W em +Z para o interior
        app.keys.insert(KeyCode::KeyW);
        assert!(!player_in_final_portal(&app.world, app.player.pos));
        let mut max_dwell = 0.0f32;
        let mut contact_before_travel = 0;
        let mut lava = false;
        for frame in 0..120 {
            app.update(0.05);
            max_dwell = max_dwell.max(app.portal_travel.inside_secs);
            lava |= app.player.in_lava;
            if app.world.dimension == Dimension::Final {
                assert!(frame < 20, "a mudança não deveria exigir quatro segundos");
                assert_eq!(contact_before_travel, 0, "viaja no primeiro passo em contato");
                assert_eq!(app.player.pos, FINAL_ARRIVAL);
                assert_eq!(app.player.vel, Vec3::ZERO);
                assert_eq!(
                    app.world
                        .get_block(FINAL_ARRIVAL.block_pos() + IVec3::new(0, -1, 0)),
                    VOID_STONE
                );
                assert_eq!(
                    app.world.get_block(IVec3::new(52, 160, 0)),
                    OBSIDIAN
                );
                assert!(!app.world.is_solid(FINAL_ARRIVAL.block_pos()));
                assert!(!app.world.is_solid(FINAL_ARRIVAL.block_pos() + IVec3::new(0, 1, 0)));
                assert_eq!(
                    app.survival
                        .inventory
                        .count_item(crate::item::ITEM_IRON_INGOT),
                    7
                );
                assert_eq!(app.survival.health, 20.0);
                assert!(!lava);
                assert_eq!(app.screen, ShellScreen::Loading);
                for _ in 0..5 {
                    app.shell_after_draw();
                }
                assert_eq!(app.screen, ShellScreen::Playing);
                app.keys.remove(&KeyCode::KeyW);
                let initial_boss_y = app.endgame.boss.as_ref().expect("chefe da ilha").pos.y;
                assert!(initial_boss_y > FINAL_ARRIVAL.y);
                app.update(0.05);
                let boss = app.endgame.boss.as_ref().expect("chefe após primeiro quadro jogável");
                assert!(boss.aabb().min.y > FINAL_ARRIVAL.y,
                    "dragão apareceu em Y={initial_boss_y} e caiu a Y={} ao entrar no End", boss.pos.y);
                eprintln!(
                    "olhos naturais={prefilled}, encaixados={inserted}, trocou em {frame} passos"
                );
                return;
            }
            contact_before_travel +=
                usize::from(player_in_final_portal(&app.world, app.player.pos));
            if app.screen == ShellScreen::Death {
                break;
            }
        }
        panic!("12/12 olhos; lâmina 9/9; {contact_before_travel} passos tocando, espera máxima {max_dwell}s, lava={lava}, tela={:?}",app.screen);
    }

    #[test]
    fn olho_jogado_do_spawn_natural_busca_fortaleza_e_sai_da_pilha() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.base_seed = SEED;
        app.world = World::new(SEED);
        let (x, y, z) = crate::generation::find_dry_spawn(SEED).unwrap();
        app.world.generate_area(ChunkPos::from_world(x, z), 1);
        let feet = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
        app.player = Player::new(feet);
        app.fall_peak_y = feet.y;
        app.player.pitch = 1.08;
        app.survival = SurvivalState::new();
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_EYE_OF_ENDER, 2));
        app.use_right(true);
        assert_eq!(app.survival.inventory.count_item(ITEM_EYE_OF_ENDER), 1);
        assert_eq!(app.endgame.projectiles.len(), 1);
        let p = app.endgame.projectiles[0];
        let (target, _) = nearest_stronghold(SEED, feet);
        let toward = center_of(target) - feet;
        let dxz = Vec3::new(toward.x, 0., toward.z).normalized();
        let vxz = Vec3::new(p.vel.x, 0., p.vel.z).normalized();
        assert_eq!(p.kind, ProjectileKind::Eye);
        assert!(vxz.dot(dxz) > 0.999 && p.vel.y > 0.);
        assert!(stronghold_centers(SEED).contains(&target));
        eprintln!("spawn {feet:?} -> fortaleza gerada {target:?}, direção horizontal verificada");
    }

    #[test]
    fn saida_end_espera_sair_so_para_rearmar_e_depois_viaja_no_contato() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.base_seed = SEED;
        app.world = World::new_dimension(SEED, Dimension::Final);
        app.world.generate_area(ChunkPos::new(0, 0), 1);
        app.inactive.clear();
        app.endgame.boss_defeated = true;
        app.endgame.exit_portal_built = true;
        assert!(!crate::endgame::build_exit_portal(&mut app.world).is_empty());
        let (x, y, z) = crate::generation::find_dry_spawn(SEED).unwrap();
        app.spawn = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
        app.player = Player::new(Vec3::new(1.5, 161., -1.08));
        app.player.yaw = std::f32::consts::PI;
        app.fall_peak_y = app.player.pos.y;
        app.survival = SurvivalState::new();
        app.screen = ShellScreen::Playing;
        app.portal_travel.needs_exit = true;
        assert!(!player_in_final_portal(&app.world, app.player.pos));
        app.keys.insert(KeyCode::KeyW);
        app.update(0.05);
        assert!(player_in_final_portal(&app.world, app.player.pos));
        assert_eq!(app.world.dimension, Dimension::Final, "trava de reentrada");
        assert!(app.portal_travel.needs_exit);
        app.keys.clear();
        app.keys.insert(KeyCode::KeyS);
        app.update(0.05);
        assert!(!player_in_final_portal(&app.world, app.player.pos));
        assert!(!app.portal_travel.needs_exit);
        assert_eq!(app.world.dimension, Dimension::Final);
        app.keys.clear();
        app.keys.insert(KeyCode::KeyW);
        app.update(0.05);
        assert_eq!(
            app.world.dimension,
            Dimension::Overworld,
            "saída imediata após rearmar"
        );
        assert_eq!(app.player.pos, app.spawn);
        assert_eq!(app.player.vel, Vec3::ZERO);
        assert_eq!(app.screen, ShellScreen::Loading);
    }
}

fn take_for_drop(slot: &mut Option<ItemStack>, all: bool) -> Option<ItemStack> {
    let stack = (*slot)?;
    if all || stack.count == 1 {
        return slot.take();
    }
    *slot = Some(ItemStack { count: stack.count - 1, ..stack });
    Some(ItemStack { count: 1, ..stack })
}

#[cfg(test)]
mod tests_q_estoque {
    use super::*;
    use crate::item::{ITEM_LOG, ITEM_STONE};
    fn mouse_in((x0,y0,x1,y1): (f32,f32,f32,f32)) -> (f32,f32) {
        ((x0+x1)*0.5,(y0+y1)*0.5)
    }

    #[test]
    fn q_inventario_larga_item_apontado_em_vez_do_selecionado() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.survival=SurvivalState::new();
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items, ITEM_LOG, 5));
        app.survival.inventory.slots[10]=Some(ItemStack::new(&app.items, ITEM_STONE, 4));
        app.open_ui(2,2);
        app.mouse_ndc=mouse_in(inventory_layout(app.aspect(),2,2).inventory[10]);
        app.drop_key();
        assert_eq!(app.survival.inventory.slots[0].unwrap().count,5);
        assert_eq!(app.survival.inventory.slots[10].unwrap().count,3);
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack.item,ITEM_STONE);
        assert_eq!(app.drops[0].stack.count,1);
    }
    #[test]
    fn q_bau_duplo_atua_na_metade_correspondente_e_ctrl_larga_pilha() {
        use crate::storage::{chest_block, ChestHalf, ChestPose};
        use crate::item::ItemName;
        let mut app=App::build(AudioEngine::silent_for_test);
        app.survival=SurvivalState::new();
        app.world=World::new(42);
        let a=IVec3::new(15,81,8);
        let b=IVec3::new(16,81,8);
        let facing=ChestFacing::North;
        app.world.set_block_quiet(a,chest_block(ChestPose{facing,half:ChestHalf::Left}));
        app.world.set_block_quiet(b,chest_block(ChestPose{facing,half:ChestHalf::Right}));
        app.player=Player::new(Vec3::new(16.5,80.0,11.5));
        let hot=ItemStack::new(&app.items,ITEM_LOG,5);
        let stored=ItemStack { name:ItemName::new("Amostra"), ..ItemStack::new(&app.items,ITEM_STONE,4) };
        app.survival.inventory.slots[0]=Some(hot);
        app.chests.entry(a).or_default().slots[0]=Some(hot);
        app.chests.entry(b).or_default().slots[0]=Some(stored);
        app.use_right(true);
        assert_eq!(app.chest_open,Some(b));
        assert!(app.ui_open);
        let layout=chest_layout_sized(app.aspect(),true);
        app.mouse_ndc=mouse_in(layout.chest[27]);
        app.keys.insert(KeyCode::ControlLeft);
        app.drop_key();
        app.drop_key();
        assert!(app.chests[&b].slots[0].is_none());
        assert_eq!(app.chests[&a].slots[0],Some(hot));
        assert_eq!(app.survival.inventory.slots[0],Some(hot));
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack,stored);
    }

    #[test]
    fn q_respeita_cursor_slot_vazio_grade_e_mantem_shift_q_fora_da_ui() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.survival=SurvivalState::new();
        let log=ItemStack::new(&app.items,ITEM_LOG,5);
        let stone=ItemStack::new(&app.items,ITEM_STONE,4);
        app.survival.inventory.slots[0]=Some(log);
        app.open_ui(3,3);
        app.craft_grid.cells[0]=Some(stone);
        let layout=inventory_layout(app.aspect(),3,3);
        app.mouse_ndc=mouse_in(layout.craft[0]);
        app.cursor_stack=Some(log);
        app.drop_key();
        assert_eq!(app.craft_grid.cells[0],Some(stone));
        assert_eq!(app.cursor_stack,Some(log));
        app.cursor_stack=None;
        for ndc in [mouse_in(layout.inventory[10]),mouse_in(layout.output),(2.0,2.0)] {
            app.mouse_ndc=ndc;
            app.drop_key();
        }
        assert!(app.drops.is_empty());
        app.mouse_ndc=mouse_in(layout.craft[0]);
        app.drop_key();
        assert_eq!(app.craft_grid.cells[0],Some(ItemStack{count:3,..stone}));
        assert_eq!(app.drops[0].stack,ItemStack{count:1,..stone});
        app.close_ui();
        app.keys.insert(KeyCode::ShiftLeft);
        app.drop_key();
        assert!(app.survival.inventory.slots[0].is_none());
        assert_eq!(app.drops.len(),2);
        assert_eq!(app.drops[1].stack,log);
    }

}

#[cfg(test)]
mod tests_mesa_encanto {
    use super::*;
    use crate::item::{ItemId, ITEM_IRON_PICKAXE};
    use crate::save::{PlayerSave, SaveExtras};

    const TABLE: IVec3 = IVec3::new(8,81,8);
    fn click(app: &mut App,(x0,y0,x1,y1): (f32,f32,f32,f32)) {
        app.mouse_ndc=((x0+x1)*0.5,(y0+y1)*0.5);
        app.ui_click(false);
    }
    fn new_app() -> App {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(42);
        app.survival=SurvivalState::new();
        app
    }
    fn stack(app: &App,id: ItemId,n: u8) -> ItemStack { ItemStack::new(&app.items,id,n) }
    fn face_station(app: &mut App) {
        app.player=Player::new(Vec3::new(8.5,80.0,11.5));
        app.use_right(true);
        assert_eq!(app.enchant_open,Some(TABLE));
    }
    fn load_station(app: &mut App) {
        let layout=enchant_layout(app.aspect());
        click(app,layout.inventory[0]);
        click(app,layout.item);
        click(app,layout.inventory[1]);
        click(app,layout.lapis);
        assert!(app.cursor_stack.is_none());
    }


    #[test]
    fn mesa_linha_vazia_app_mexeu_so_na_terceira_e_reabriu() {
        use std::{fs, time::{SystemTime, UNIX_EPOCH}};
        struct Scratch(std::path::PathBuf);
        impl Drop for Scratch {
            fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
        }
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temp = Scratch(std::env::temp_dir().join(format!("tc-mesa-linhas-{}-{nonce}", std::process::id())));
        fs::create_dir(&temp.0).unwrap();

        for java_layout in [false, true] {
            let mut app = new_app();
            let dir = temp.0.join(if java_layout { "java" } else { "base" });
            fs::create_dir(&dir).unwrap();
            let path = dir.join(crate::shell::WORLD_SAVE_FILE);
            app.current_world = Some(WorldEntry {
                name: "QA Linhas da mesa".into(), slug: "qa-mesa-linhas".into(),
                dir, save_path: path.clone(), seed: Some(42), mode: None,
                size_bytes: 0, modified_unix: None,
            });
            app.screen = ShellScreen::Playing;
            app.world.set_block_quiet(TABLE, ENCHANTING_TABLE);
            let pick = stack(&app, ITEM_IRON_PICKAXE, 1);
            let lapis = stack(&app, ITEM_LAPIS, 4);
            app.survival.inventory.slots[0] = Some(pick);
            app.survival.inventory.slots[1] = Some(lapis);
            app.survival.enchant_seed = u32::MAX as u64;
            app.survival.experience.add(55); // nível 5, requisito da terceira é 6.
            assert_eq!(app.survival.experience.level, 5);
            face_station(&mut app);
            let layout = if java_layout { crate::hud::java_enchant_layout(1280,720) }
                else { app.enchant_layout_for().0 };
            let press = |app: &mut App, rect| {
                if java_layout {
                    let (l,b,r,t): (f32,f32,f32,f32) = rect;
                    app.mouse_ndc = ((l+r)*0.5,(b+t)*0.5);
                    app.enchant_click_at(TABLE,&layout,false);
                } else {
                    click(app,rect);
                }
            };
            press(&mut app,layout.inventory[0]);
            press(&mut app,layout.item);
            press(&mut app,layout.inventory[1]);
            press(&mut app,layout.lapis);
            assert!(app.cursor_stack.is_none());
            let (views, power) = app.enchant_option_views(TABLE, app.enchanting[&TABLE]);
            assert_eq!(power, 0);
            assert_eq!(views[0].as_ref().unwrap().requirement, 1);
            assert!(views[1].is_none(), "a linha intermediária fica vazia");
            let last = views[2].as_ref().unwrap();
            assert_eq!((last.requirement, last.cost, last.affordable), (6,3,false));

            press(&mut app,layout.options[1]);
            press(&mut app,layout.options[2]);
            assert_eq!(app.enchanting[&TABLE].item, Some(pick));
            assert_eq!(app.enchanting[&TABLE].lapis, Some(lapis));
            assert_eq!(app.survival.experience.level, 5);
            assert_eq!(app.survival.enchant_seed, u32::MAX as u64);

            app.survival.experience.add(17); // nível 6
            assert_eq!(app.survival.experience.level, 6);
            press(&mut app,layout.options[1]);
            assert_eq!(app.enchanting[&TABLE].item, Some(pick));
            assert!(app.enchant_option_views(TABLE, app.enchanting[&TABLE]).0[2].as_ref().unwrap().affordable);
            press(&mut app,layout.options[2]);
            let result = app.enchanting[&TABLE].item.unwrap();
            assert!(!result.enchants.is_empty());
            assert_eq!(app.enchanting[&TABLE].lapis.unwrap().count, 1);
            assert_eq!(app.survival.experience.level, 3);
            let new_seed = app.survival.enchant_seed;
            assert_ne!(new_seed, u32::MAX as u64);
            assert!(app.close_ui_key(KeyCode::Escape));
            assert!(app.save_game());
            app.load_save_from(&path).unwrap();
            assert_eq!(app.survival.experience.level,3);
            assert_eq!(app.survival.enchant_seed,new_seed);
            assert_eq!(app.survival.inventory.count_item(ITEM_LAPIS),1);
            assert_eq!(app.survival.inventory.count_item(ITEM_IRON_PICKAXE),1);
            assert!(app.survival.inventory.slots.contains(&Some(result)));
            assert!(app.drops.is_empty());
        }
        println!("ENCHANT_ROWS_APP_OK layouts=2 empty_row=1 xp=3 lapis=1 reopened=2");
    }

    #[test]
    fn primeiro_encanto_por_clique_e_fechar_devolve_ferramenta_e_lapis() {
        let mut app=new_app();
        app.world.set_block_quiet(TABLE,ENCHANTING_TABLE);
        app.survival.inventory.slots[0]=Some(stack(&app,ITEM_IRON_PICKAXE,1));
        app.survival.inventory.slots[1]=Some(stack(&app,ITEM_LAPIS,5));
        app.survival.experience.add(128);
        face_station(&mut app);
        load_station(&mut app);
        let xp=app.survival.experience.level;
        let layout=enchant_layout(app.aspect());
        click(&mut app,layout.options[0]);
        let state=app.enchanting[&TABLE];
        let output=state.item.unwrap();
        assert!(!output.enchants.is_empty(),"clique válido antes de fechar");
        assert_eq!(state.lapis.unwrap().count,4);
        assert_eq!(app.survival.experience.level,xp-1);
        assert!(app.close_ui_key(KeyCode::KeyE));
        assert!(app.survival.inventory.slots.contains(&Some(output)),
            "sair pelo gesto normal não pode prender a ferramenta na mesa");
        assert_eq!(app.survival.inventory.count_item(ITEM_LAPIS),4);
        assert!(app.drops.is_empty());
        face_station(&mut app);
        assert_eq!(app.enchanting[&TABLE],EnchantingState::new());
    }

    #[test]
    fn fechar_com_inventario_cheio_dropa_uma_vez_e_reabre_save_sem_duplicar() {
        use crate::item::ITEM_STONE;
        let mut app=new_app();
        app.world.set_block(TABLE,ENCHANTING_TABLE);
        app.survival.inventory.slots[0]=Some(stack(&app,ITEM_IRON_PICKAXE,1));
        app.survival.inventory.slots[1]=Some(stack(&app,ITEM_LAPIS,5));
        face_station(&mut app);
        load_station(&mut app);
        let filler=Some(stack(&app,ITEM_STONE,64));
        app.survival.inventory.slots.fill(filler);
        assert!(app.close_ui_key(KeyCode::Escape));
        assert!(!app.close_ui_key(KeyCode::Escape));
        assert_eq!(app.drops.len(),2);
        assert!(!app.enchanting.contains_key(&TABLE));
        app.world.set_drop_records(&app.drops,&app.items).unwrap();
        let player=PlayerSave::new(app.player.pos,app.player.yaw,app.player.pitch,app.player.pos,
            app.survival.clone());
        let empty=std::collections::HashMap::new();
        let furnaces=std::collections::HashMap::new();
        let timers=std::collections::HashMap::new();
        let anvils=std::collections::HashMap::new();
        let extras=SaveExtras{furnaces:&furnaces,chests:&empty,button_timers:&timers,
            enchanting:&app.enchanting,anvils:&anvils,tech:None,village:None,endgame:None,
            structures:None,brewing:None,wither:None,beacons:None};
        let bytes=crate::save::game_to_bytes_extras(&app.world,Some(&player),&extras);
        let mut reopened=crate::save::game_from_bytes(&bytes).unwrap();
        assert!(reopened.enchanting.is_empty());
        let recovered=reopened.world.take_drop_records();
        assert_eq!(recovered.len(),2);
        assert_eq!(recovered.iter().map(|d|d.stack).collect::<Vec<_>>(),
            app.drops.iter().map(|d|d.stack).collect::<Vec<_>>());
        assert!(reopened.world.take_drop_records().is_empty());
        assert!(reopened.player.unwrap().survival.inventory.slots.iter()
            .flatten().all(|held| held.item==ITEM_STONE && held.count==64));
    }

    #[test]
    fn abrir_outra_mesa_limpa_apenas_a_sessao_anterior() {
        let mut app=new_app();
        app.world.set_block(TABLE,ENCHANTING_TABLE);
        app.survival.inventory.slots[0]=Some(stack(&app,ITEM_IRON_PICKAXE,1));
        app.survival.inventory.slots[1]=Some(stack(&app,ITEM_LAPIS,5));
        let other=TABLE+IVec3::new(1,0,0);
        app.world.set_block(other,ENCHANTING_TABLE);
        let legacy=EnchantingState{item:None,lapis:Some(stack(&app,ITEM_LAPIS,3))};
        app.enchanting.insert(other,legacy);
        face_station(&mut app);
        load_station(&mut app);
        app.open_enchant(other);
        assert_eq!(app.enchant_open,Some(other));
        assert_eq!(app.enchanting[&other],legacy);
        assert!(!app.enchanting.contains_key(&TABLE));
        assert_eq!(app.survival.inventory.count_item(ITEM_IRON_PICKAXE),1);
        assert_eq!(app.survival.inventory.count_item(ITEM_LAPIS),5);
        app.close_ui();
        assert_eq!(app.survival.inventory.count_item(ITEM_LAPIS),8);
        assert!(app.enchanting.is_empty());
        assert!(app.drops.is_empty());
    }


    #[test]
    fn sobrevive_mina_crafta_instala_e_encanta_sem_xp_injetado() {
        use crate::block::{DIAMOND_ORE,LAPIS_ORE,OBSIDIAN};
        use crate::item::{ITEM_BOOK,ITEM_DIAMOND,ITEM_DIAMOND_PICKAXE,ITEM_ENCHANTING_TABLE,
            ITEM_LEATHER,ITEM_OBSIDIAN,ITEM_PAPER,ITEM_SUGAR_CANE};
        let mut app=new_app();
        let mine=|app:&mut App,id,slot|{
            for x in 7..=9 {for z in 7..=12 {
                app.world.set_block_quiet(IVec3::new(x,79,z),STONE);
            }}
            app.world.set_block_quiet(TABLE,id);
            app.player=Player::new(Vec3::new(8.5,80.0,11.5));
            app.survival.inventory.selected=slot;
            app.grabbed=true;
            app.mouse_left=true;
            for _ in 0..700 {
                if app.world.get_block(TABLE).is_air() {break;}
                app.break_tick(0.05);
            }
            assert!(app.world.get_block(TABLE).is_air(),"quebrou {id:?}");
            app.mouse_left=false;
            app.player.pos=Vec3::new(8.5,80.0,8.5);
            for _ in 0..100 {
                update_drops(&mut app.drops,&app.world,app.player.pos,
                    &mut app.survival.inventory,&app.items,0.05);
                let xp=update_xp_orbs(&mut app.orbs,&app.world,app.player.pos,0.05);
                app.survival.experience.add(xp);
            }
            assert!(app.drops.is_empty() && app.orbs.is_empty(),"coletou {id:?}");
        };
        let find=|app:&App,id| app.survival.inventory.slots.iter()
            .position(|s|s.is_some_and(|s|s.item==id)).unwrap();
        let craft=|app:&mut App,inputs:&[(usize,ItemId)],out,n|{
            app.open_ui(3,3);
            let layout=inventory_layout(app.aspect(),3,3);
            for &(cell,id) in inputs {
                let slot=find(app,id);
                click(app,layout.inventory[slot]);
                let (x0,y0,x1,y1)=layout.craft[cell];
                app.mouse_ndc=((x0+x1)*0.5,(y0+y1)*0.5);
                app.ui_click(true);
                if app.cursor_stack.is_some() { click(app,layout.inventory[slot]); }
                assert!(app.cursor_stack.is_none());
            }
            click(app,layout.output);
            assert_eq!(app.cursor_stack.map(|s|(s.item,s.count)),Some((out,n)));
            app.close_ui(); // devolve o produto no cursor ao inventário
        };

        app.survival.inventory.slots[0]=Some(stack(&app,ITEM_IRON_PICKAXE,1));
        // Cana e couro já obtidos: o recorte começa na primeira mineração.
        app.survival.inventory.slots[1]=Some(stack(&app,ITEM_SUGAR_CANE,3));
        app.survival.inventory.slots[2]=Some(stack(&app,ITEM_LEATHER,1));
        for _ in 0..5 {mine(&mut app,DIAMOND_ORE,0);}
        app.survival.inventory.slots[8]=Some(stack(&app,crate::item::ITEM_STICK,2));
        craft(&mut app,&[(0,ITEM_DIAMOND),(1,ITEM_DIAMOND),(2,ITEM_DIAMOND),
            (4,crate::item::ITEM_STICK),(7,crate::item::ITEM_STICK)],ITEM_DIAMOND_PICKAXE,1);
        for _ in 0..4 {let pick=find(&app,ITEM_DIAMOND_PICKAXE); mine(&mut app,OBSIDIAN,pick);}
        for _ in 0..4 {mine(&mut app,LAPIS_ORE,0);}
        assert!(app.survival.experience.level >= 2);
        craft(&mut app,&[(0,ITEM_SUGAR_CANE),(1,ITEM_SUGAR_CANE),(2,ITEM_SUGAR_CANE)],ITEM_PAPER,3);
        craft(&mut app,&[(0,ITEM_LEATHER),(1,ITEM_PAPER),(2,ITEM_PAPER),(3,ITEM_PAPER)],ITEM_BOOK,1);
        craft(&mut app,&[(1,ITEM_BOOK),(3,ITEM_DIAMOND),(4,ITEM_OBSIDIAN),(5,ITEM_DIAMOND),
            (6,ITEM_OBSIDIAN),(7,ITEM_OBSIDIAN),(8,ITEM_OBSIDIAN)],ITEM_ENCHANTING_TABLE,1);
        let table_slot=find(&app,ITEM_ENCHANTING_TABLE);
        app.survival.inventory.selected=table_slot;
        app.world.set_block_quiet(TABLE+IVec3::new(0,0,-1),STONE);
        app.player=Player::new(Vec3::new(8.5,80.0,11.5));
        app.use_right(true);
        assert_eq!(app.world.get_block(TABLE),ENCHANTING_TABLE);
        assert_eq!(app.survival.inventory.count_item(ITEM_ENCHANTING_TABLE),0);
        face_station(&mut app);
        let layout=enchant_layout(app.aspect());
        let pick=find(&app,ITEM_IRON_PICKAXE);
        let lapis=find(&app,ITEM_LAPIS);
        let before=app.survival.inventory.count_item(ITEM_LAPIS);
        click(&mut app,layout.inventory[pick]);
        click(&mut app,layout.item);
        click(&mut app,layout.inventory[lapis]);
        click(&mut app,layout.lapis);
        click(&mut app,layout.options[0]);
        let result=app.enchanting[&TABLE].item.unwrap();
        assert!(!result.enchants.is_empty());
        app.close_ui();
        assert!(app.survival.inventory.slots.contains(&Some(result)));
        assert_eq!(app.survival.inventory.count_item(ITEM_LAPIS),before-1);
    }


    #[test]
    fn morte_com_mesa_aberta_larga_os_dois_slots_sem_conservar_na_mochila() {
        let mut app=new_app();
        app.world.set_block(TABLE,ENCHANTING_TABLE);
        let pick=stack(&app,ITEM_IRON_PICKAXE,1);
        let lapis=stack(&app,ITEM_LAPIS,5);
        app.survival.inventory.slots[0]=Some(pick);
        app.survival.inventory.slots[1]=Some(lapis);
        face_station(&mut app);
        load_station(&mut app);
        app.on_player_death();
        assert!(app.survival.inventory.slots.iter().all(Option::is_none));
        assert!(!app.enchanting.contains_key(&TABLE));
        assert_eq!(app.drops.iter().map(|d|d.stack).collect::<Vec<_>>(),vec![pick,lapis]);
    }

    #[test]
    fn troca_dimensao_devolve_fluxo_de_origem_sem_tocar_mesa_legada_do_destino() {
        let mut app=new_app();
        app.world.set_block(TABLE,ENCHANTING_TABLE);
        app.survival.inventory.slots[0]=Some(stack(&app,ITEM_IRON_PICKAXE,1));
        app.survival.inventory.slots[1]=Some(stack(&app,ITEM_LAPIS,5));
        let legacy=EnchantingState{item:None,lapis:Some(stack(&app,ITEM_LAPIS,3))};
        app.inactive_mut(Dimension::Infernal).enchanting.insert(TABLE,legacy);
        face_station(&mut app);
        load_station(&mut app);
        app.swap_to_dimension(Dimension::Infernal);
        assert_eq!(app.world.dimension,Dimension::Infernal);
        assert_eq!(app.enchanting[&TABLE],legacy);
        assert_eq!(app.survival.inventory.count_item(ITEM_LAPIS),5);
        assert_eq!(app.survival.inventory.count_item(ITEM_IRON_PICKAXE),1);
        assert!(app.inactive_mut(Dimension::Overworld).enchanting.is_empty());
    }

}

#[cfg(test)]
mod tests_pocao_ciclo {
    use super::*;
    use crate::alchemy::{brew_step,BREW_SECS,BREWS_PER_BLAZE_POWDER};
    use crate::block::{BREWING_STAND,WATER};
    use crate::item::{ItemId,ITEM_SUGAR,ITEM_NETHER_WART,ITEM_WATER_BOTTLE};
    use crate::save::{PlayerSave,SaveExtras};

    const STAND: IVec3=IVec3::new(8,81,8);
    fn click(app:&mut App,(x0,y0,x1,y1):(f32,f32,f32,f32)) {
        app.mouse_ndc=((x0+x1)*0.5,(y0+y1)*0.5);
        app.ui_click(false);
    }
    fn player_world()->App {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(42);
        app.survival=SurvivalState::new();
        app.player=Player::new(Vec3::new(8.5,80.,11.5));
        app
    }
    fn stock(app:&mut App,slot:usize,id:ItemId,n:u8) {
        app.survival.inventory.slots[slot]=Some(ItemStack::new(&app.items,id,n));
    }
    fn open_stand(app:&mut App) -> crate::hud::BrewingLayout {
        app.use_right(true);
        assert_eq!(app.brewing_open,Some(STAND));
        brewing_layout(app.aspect())
    }
    fn step(app:&mut App,secs:f32) {
        // Mesma cadência discreta que a casca envia ao suporte.
        for _ in 0..(secs*20.0).round() as usize {
            app.brewing.get_mut(&STAND).unwrap().tick(0.05);
        }
    }
    fn save_and_reopen(app:&App)->crate::save::SaveGame {
        let player=PlayerSave::new(app.player.pos,app.player.yaw,app.player.pitch,app.player.pos,
            app.survival.clone());
        let chest=std::collections::HashMap::new();
        let furnaces=std::collections::HashMap::new();
        let timers=std::collections::HashMap::new();
        let enchant=std::collections::HashMap::new();
        let anvils=std::collections::HashMap::new();
        let extras=SaveExtras{furnaces:&furnaces,chests:&chest,button_timers:&timers,
            enchanting:&enchant,anvils:&anvils,tech:None,village:None,endgame:None,
            structures:None,brewing:Some(&app.brewing),wither:None,beacons:None};
        crate::save::game_from_bytes(&crate::save::game_to_bytes_extras(
            &app.world,Some(&player),&extras)).unwrap()
    }

    #[test]
    fn pocao_arremessavel_inverte_cura_e_dano_sem_duplicar_estrela() {
        let mut app = player_world();
        let pos = Vec3::new(4.0, 80.0, 4.0);
        let potion = |kind| crate::alchemy::potion_item(crate::alchemy::PotionSpec {
            kind: PotionKind::Effect(kind),
            variant: crate::alchemy::PotionVariant::Base,
            splash: true,
        });
        let mut boss = crate::wither::WitherBoss::new(pos);
        boss.charge_timer = 0.0;
        boss.health = 5.0;
        app.wither = Some(boss);
        app.splash_impact(pos, potion(EffectKind::Harming));
        assert_eq!(app.wither.as_ref().unwrap().health, 9.0);
        app.splash_impact(pos, potion(EffectKind::Healing));
        assert_eq!(app.wither.as_ref().unwrap().health, 3.0);
        for _ in 0..2 {
            app.splash_impact(pos, potion(EffectKind::Healing));
        }
        assert!(app.wither.is_none());
        assert_eq!(app.drops.iter().filter(|d| d.stack.item == ITEM_NETHER_STAR).count(), 1);
    }

    #[test]
    fn suporte_q_descarta_slots_reais_sem_perder_cargas_nem_duplicar() {
        use std::{fs, time::{SystemTime, UNIX_EPOCH}};
        struct Temp(std::path::PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
        }
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = Temp(std::env::temp_dir().join(format!("tc-brewing-q-{}-{stamp}", std::process::id())));
        fs::create_dir_all(&dir.0).unwrap();
        let path = dir.0.join(crate::shell::WORLD_SAVE_FILE);
        let mut app = player_world();
        app.current_world = Some(WorldEntry {
            name: "QA Descarte no suporte".into(), slug: "qa-suporte-q".into(),
            dir: dir.0.clone(), save_path: path.clone(), seed: None, mode: None,
            size_bytes: 0, modified_unix: None,
        });
        app.world.set_block(STAND, BREWING_STAND);
        app.player.pitch = -0.15;
        app.use_right(true);
        assert_eq!(app.brewing_open, Some(STAND));

        let powder = ItemStack::new(&app.items, ITEM_BLAZE_POWDER, 6);
        let wart = ItemStack::new(&app.items, ITEM_NETHER_WART, 4);
        let bottle = ItemStack::new(&app.items, ITEM_WATER_BOTTLE, 1);
        let sugar = ItemStack::new(&app.items, ITEM_SUGAR, 3);
        let state = app.brewing.get_mut(&STAND).unwrap();
        state.fuel = Some(powder);
        state.ingredient = Some(wart);
        state.bottles = [Some(bottle), Some(bottle), None];
        state.fuel_charges = 17;
        app.survival.inventory.slots[0] = Some(sugar);
        let layout = app.brewing_layout_for().0;
        let hover = |app: &mut App, (l, b, r, t): (f32, f32, f32, f32)| {
            app.mouse_ndc = ((l+r)*0.5, (b+t)*0.5);
        };
        hover(&mut app, layout.fuel);
        app.cursor_stack = Some(bottle);
        app.drop_key();
        assert!(app.drops.is_empty());
        app.cursor_stack = None;
        app.drop_key();
        assert_eq!(app.brewing[&STAND].fuel, Some(ItemStack { count: 5, ..powder }));

        hover(&mut app, layout.ingredient);
        app.keys.insert(KeyCode::ControlLeft);
        app.drop_key();
        app.keys.remove(&KeyCode::ControlLeft);
        assert_eq!(app.brewing[&STAND].ingredient, None);

        hover(&mut app, layout.bottles[0]);
        app.drop_key();
        app.drop_key(); // slot vazio não descarta o item selecionado.
        hover(&mut app, layout.inventory[0]);
        app.drop_key();
        let dropped = vec![ItemStack { count: 1, ..powder }, wart, bottle, ItemStack { count: 1, ..sugar }];
        let stacks = |app: &App| app.drops.iter().map(|d| d.stack).collect::<Vec<_>>();
        let expected = app.brewing[&STAND];
        assert_eq!(expected.bottles, [None, Some(bottle), None]);
        assert_eq!(expected.fuel_charges, 17);
        assert_eq!(stacks(&app), dropped);
        assert!(app.save_game());
        app.load_save_from(&path).unwrap();
        assert_eq!(app.brewing[&STAND], expected);
        assert_eq!(stacks(&app), dropped);
        assert_eq!(app.survival.inventory.slots[0], Some(ItemStack { count: 2, ..sugar }));
        println!("BREW_Q_DROP_OK slots=4 drops=4 charges=17 reopened=1");
    }

    #[test]
    fn suporte_shift_prioriza_combustivel_e_envia_ao_ingrediente_se_cheio() {
        let mut app = player_world();
        app.world.set_block(STAND, BREWING_STAND);
        app.open_brewing(STAND);
        app.keys.insert(KeyCode::ShiftLeft);
        let layout = crate::hud::java_brewing_layout(1280,720);
        let (l,b,r,t) = layout.inventory[0];
        let click = |app: &mut App| {
            app.mouse_ndc = ((l+r)*0.5,(b+t)*0.5);
            app.brewing_click_at(STAND, &layout, false);
            assert!(app.cursor_stack.is_none());
        };
        let powder_base = ItemStack::new(&app.items, ITEM_BLAZE_POWDER, 1);
        let powder = |count| ItemStack { count, ..powder_base };
        app.brewing.get_mut(&STAND).unwrap().fuel = Some(powder(63));
        stock(&mut app,0,ITEM_BLAZE_POWDER,3);
        click(&mut app);
        assert_eq!(app.brewing[&STAND].fuel,Some(powder(64)));
        assert!(app.brewing[&STAND].ingredient.is_none(),"transferência parcial não cai no ingrediente");
        assert_eq!(app.survival.inventory.slots[0],Some(powder(2)));
        click(&mut app);
        assert_eq!(app.brewing[&STAND].ingredient,Some(powder(2)));
        assert!(app.survival.inventory.slots[0].is_none());

        app.brewing.get_mut(&STAND).unwrap().ingredient = Some(powder(64));
        stock(&mut app,0,ITEM_BLAZE_POWDER,3);
        click(&mut app);
        assert_eq!(app.brewing[&STAND].fuel,Some(powder(64)));
        assert_eq!(app.brewing[&STAND].ingredient,Some(powder(64)));
        assert_eq!(app.survival.inventory.slots[0],Some(powder(3)));

        let opened = save_and_reopen(&app);
        assert_eq!(opened.brewing[&STAND].fuel,Some(powder(64)));
        assert_eq!(opened.brewing[&STAND].ingredient,Some(powder(64)));
        assert_eq!(opened.player.unwrap().survival.inventory.slots[0],Some(powder(3)));
        println!("BREW_SHIFT_BLAZE_OK fuel=64 ingredient=64 backpack=3 reopened=1");
    }

    #[test]
    fn suporte_java_move_tres_frascos_e_prepara_sem_mudar_as_cargas() {
        let mut app=player_world();
        app.world.set_block(STAND,BREWING_STAND);
        app.open_brewing(STAND);
        for i in 0..3 {
            stock(&mut app,i,ITEM_WATER_BOTTLE,1);
        }
        stock(&mut app,3,ITEM_BLAZE_POWDER,1);
        stock(&mut app,4,ITEM_NETHER_WART,1);
        let p=crate::hud::java_brewing_layout(1280,720);
        for (i,rect) in p.bottles.into_iter().chain([p.fuel,p.ingredient]).enumerate() {
            for (l,b,r,t) in [p.inventory[i],rect] {
                app.mouse_ndc=((l+r)*0.5,(b+t)*0.5);
                app.brewing_click_at(STAND,&p,false);
            }
            assert!(app.cursor_stack.is_none());
        }
        step(&mut app,BREW_SECS+0.2);
        let state=app.brewing[&STAND];
        let awkward=brew_step(ITEM_WATER_BOTTLE,ITEM_NETHER_WART).unwrap();
        assert!(state.bottles.iter().all(|b| b.is_some_and(|s|s.item==awkward)));
        assert_eq!(state.fuel_charges,BREWS_PER_BLAZE_POWDER-1);
        assert!(state.ingredient.is_none());
    }

    #[test]
    fn rota_normal_frasco_combustivel_ingrediente_coleta_bebe_e_reabre() {
        let mut app=player_world();
        stock(&mut app,0,ITEM_GLASS_BOTTLE,1);
        stock(&mut app,1,ITEM_BLAZE_POWDER,1);
        stock(&mut app,2,ITEM_NETHER_WART,1);
        stock(&mut app,3,ITEM_SUGAR,1);
        app.world.set_block_quiet(STAND,WATER);
        app.player.pitch=-0.15;
        app.use_right(true);
        assert_eq!(app.survival.inventory.count_item(ITEM_WATER_BOTTLE),1);
        let bottle=app.survival.inventory.slots.iter()
            .position(|s|s.is_some_and(|s|s.item==ITEM_WATER_BOTTLE)).unwrap();
        app.world.set_block(STAND,BREWING_STAND);
        app.player.pitch=-0.15;
        let layout=open_stand(&mut app);
        for (slot,target) in [(bottle,layout.bottles[0]),(1,layout.fuel),(2,layout.ingredient)] {
            click(&mut app,layout.inventory[slot]);
            click(&mut app,target);
            assert!(app.cursor_stack.is_none());
        }
        step(&mut app,BREW_SECS-0.1);
        assert_eq!(app.brewing[&STAND].bottles[0].unwrap().item,ITEM_WATER_BOTTLE);
        step(&mut app,0.2);
        let base=brew_step(ITEM_WATER_BOTTLE,ITEM_NETHER_WART).unwrap();
        assert_eq!(app.brewing[&STAND].bottles[0].unwrap().item,base);
        click(&mut app,layout.inventory[3]);
        click(&mut app,layout.ingredient);
        app.close_ui();
        step(&mut app,BREW_SECS+0.2);
        let speed=brew_step(base,ITEM_SUGAR).unwrap();
        assert_eq!(app.brewing[&STAND].bottles[0].unwrap().item,speed);
        assert_eq!(app.brewing[&STAND].fuel_charges,BREWS_PER_BLAZE_POWDER-2);
        let layout=open_stand(&mut app);
        click(&mut app,layout.bottles[0]);
        click(&mut app,layout.inventory[0]);
        app.close_ui();
        app.grabbed=true;
        app.player.yaw=std::f32::consts::FRAC_PI_2; // não mirar o suporte
        app.mouse_right=true;
        app.use_right(true);
        assert!(app.drink.is_some());
        for _ in 0..30 {app.drink_tick(0.05);}
        assert_eq!(app.survival.inventory.count_item(speed),1);
        assert!(!app.survival.effects.has(EffectKind::Speed));
        for _ in 0..4 {app.drink_tick(0.05);}
        assert_eq!(app.survival.inventory.count_item(speed),0);
        assert_eq!(app.survival.inventory.count_item(ITEM_GLASS_BOTTLE),1);
        assert!(app.brewing[&STAND].bottles.iter().all(Option::is_none));
        let remaining=app.survival.effects.get(EffectKind::Speed).unwrap().remaining;
        assert_eq!(remaining,180.0);
        let opened=save_and_reopen(&app);
        let surv=opened.player.unwrap().survival;
        assert_eq!(surv.effects.get(EffectKind::Speed).unwrap().remaining,remaining);
        assert_eq!(surv.inventory.count_item(ITEM_GLASS_BOTTLE),1);
        assert_eq!(surv.inventory.count_item(speed),0);
        assert!(opened.brewing[&STAND].bottles.iter().all(Option::is_none));
    }

    #[test]
    fn trocar_ingrediente_valido_por_clique_nao_herda_preparo() {
        let mut app=player_world();
        app.world.set_block(STAND,BREWING_STAND);
        app.player.pitch=-0.15;
        let base=brew_step(ITEM_WATER_BOTTLE,ITEM_NETHER_WART).unwrap();
        for (slot,id) in [(0,base),(1,ITEM_BLAZE_POWDER),(2,ITEM_SUGAR),(3,ITEM_BLAZE_POWDER)] {
            stock(&mut app,slot,id,1);
        }
        let layout=open_stand(&mut app);
        for (slot,target) in [(0,layout.bottles[0]),(1,layout.fuel),(2,layout.ingredient)] {
            click(&mut app,layout.inventory[slot]);
            click(&mut app,target);
        }
        step(&mut app,19.5);
        assert!(app.brewing[&STAND].brew_remaining < 0.6);
        click(&mut app,layout.inventory[3]);
        click(&mut app,layout.ingredient); // troca atômica: açúcar fica no cursor
        assert_eq!(app.cursor_stack.unwrap().item,ITEM_SUGAR);
        assert_eq!(app.brewing[&STAND].ingredient.unwrap().item,ITEM_BLAZE_POWDER);
        let mut reopened=save_and_reopen(&app);
        let loaded=reopened.brewing.get_mut(&STAND).unwrap();
        assert_eq!(loaded.brew_remaining,0.0,"save antes do próximo tick não herda tempo");
        assert!(!loaded.tick(0.8));
        assert_eq!(loaded.bottles[0].unwrap().item,base);
        step(&mut app,0.8);
        assert_eq!(app.brewing[&STAND].bottles[0].unwrap().item,base,
            "pó de blaze não pode aproveitar os 19,5 segundos do açúcar");
        assert!(app.brewing[&STAND].brew_remaining > 19.0);
        step(&mut app,19.5);
        let strength=brew_step(base,ITEM_BLAZE_POWDER).unwrap();
        assert_eq!(app.brewing[&STAND].bottles[0].unwrap().item,strength);
        assert!(app.brewing[&STAND].ingredient.is_none());
    }

    #[test]
    fn mesmo_ingrediente_entre_passos_e_reabertura_mantem_prazo() {
        let mut app=player_world();
        app.world.set_block(STAND,BREWING_STAND);
        app.player.pitch=-0.15;
        let base=brew_step(ITEM_WATER_BOTTLE,ITEM_NETHER_WART).unwrap();
        for (slot,id) in [(0,base),(1,ITEM_BLAZE_POWDER),(2,ITEM_SUGAR)] {
            stock(&mut app,slot,id,1);
        }
        let layout=open_stand(&mut app);
        for (slot,target) in [(0,layout.bottles[0]),(1,layout.fuel),(2,layout.ingredient)] {
            click(&mut app,layout.inventory[slot]);
            click(&mut app,target);
        }
        step(&mut app,12.0);
        let remaining=app.brewing[&STAND].brew_remaining;
        let reopened=save_and_reopen(&app);
        let mut loaded=reopened.brewing[&STAND];
        assert_eq!(loaded.brew_remaining.to_bits(),remaining.to_bits());
        click(&mut app,layout.ingredient);
        click(&mut app,layout.ingredient);
        assert!(app.cursor_stack.is_none());
        step(&mut app,0.2);
        assert!(app.brewing[&STAND].brew_remaining < remaining);
        assert!(app.brewing[&STAND].brew_remaining > remaining-0.3);
        let speed=brew_step(base,ITEM_SUGAR).unwrap();
        assert!(loaded.tick(remaining+0.01));
        assert_eq!(loaded.bottles[0].unwrap().item,speed);
        step(&mut app,remaining);
        assert_eq!(app.brewing[&STAND].bottles[0].unwrap().item,speed);
        assert_eq!(app.brewing[&STAND].fuel_charges,BREWS_PER_BLAZE_POWDER-1);
    }

}

#[cfg(test)]
mod dot_feedback_vaca {
    use super::*;
    use crate::item::{ITEM_BUCKET, ITEM_MILK_BUCKET, ITEM_WHEAT};
    mod fixture {
        use crate as jogo_voxel;
        include!("../../examples/dot_qa_vaca_reteste.rs");
    }
    fn app_on_qa() -> (App,IVec3) {
        let (world, saved, gate) = fixture::scene();
        let path=std::env::temp_dir().join(format!("techcraft-cows-{}-{:?}.dvxl",std::process::id(),std::thread::current().id()));
        save::save_game(&world,&saved,&HashMap::new(),&path).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        let result=app.load_save_from(&path);
        std::fs::remove_file(path).unwrap();
        result.unwrap();
        app.eco=None;
        app.grabbed=true;
        app.screen=ShellScreen::Playing;
        (app,gate)
    }
    fn aim(app:&mut App,p:Vec3) {
        let v=p-app.player.eye();
        app.player.yaw=(-v.x).atan2(-v.z);
        app.player.pitch=v.y.atan2((v.x*v.x+v.z*v.z).sqrt());
    }
    fn click(app:&mut App) {
        app.mouse_right=true;
        app.place_timer=0.25;
        app.viewmodel.trigger_swing();
        app.use_right(true);
        app.mouse_right=false;
    }
    #[test]
    fn dot_vacas_ordenhar_duas_baias_apos_espera_e_abrir_para_o_bezerro() {
        for wait in [20,60] {
            let (mut app,gate)=app_on_qa();
            for _ in 0..wait {app.update(0.05);}
            let center=|app:&App,id| app.mobs.iter().find(|m|m.id==id).unwrap().pos+Vec3::new(0.,0.9,0.);
            let left=center(&app,fixture::ADULT);
            let right=center(&app,fixture::ADULT+2);
            assert!(left.x<8.0&&right.x>9.0);
            aim(&mut app,left);
            click(&mut app);
            assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_MILK_BUCKET,"wait {wait}, ray {:?}",raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).map(|h|h.block));
            app.survival.inventory.selected=2;
            aim(&mut app,right);
            click(&mut app);
            assert_eq!(app.survival.inventory.held().unwrap().count,2);
            assert_eq!(app.survival.inventory.count_item(ITEM_MILK_BUCKET),2);
            app.survival.inventory.selected=1;
            aim(&mut app,left);
            click(&mut app);
            aim(&mut app,right);
            click(&mut app);
            assert_eq!(app.survival.inventory.count_item(ITEM_WHEAT),6);
            assert!(app.mobs.iter().filter(|m|m.kind==MobKind::Cow).all(|m|matches!(m.breeding,crate::breeding::AnimalAge::InLove { .. })));
            for _ in 0..60 {app.update(0.05);}
            assert!(!app.mobs.iter().any(|m|m.kind==MobKind::Cow&&m.is_juvenile()));
            app.survival.inventory.selected=3;
            let target=Vec3::new(gate.x as f32+0.5,gate.y as f32+0.80,gate.z as f32+0.5);
            aim(&mut app,target);
            click(&mut app);
            assert_eq!(crate::block::gate_info(app.world.get_block(gate)),Some((true,2)),
                "mira do portão: {:?}",raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).map(|h|h.block));
            let mut found=None;
            for tick in 1..=100 {
                app.update(0.05);
                if app.mobs.iter().any(|m|m.kind==MobKind::Cow&&m.is_juvenile()){
                    found=Some(tick);break;
                }
            }
            assert!(found.is_some(),"wait {wait}; posições {:?}",app.mobs.iter().filter(|m|m.kind==MobKind::Cow).map(|m|m.pos).collect::<Vec<_>>());
            for _ in 0..40 {app.update(0.05);}
            assert_eq!(app.mobs.iter().filter(|m|m.kind==MobKind::Cow&&m.is_juvenile()).count(),1);
            let records=crate::farm_save::snapshot(&app.mobs,app.farm_clock);
            assert_eq!(records.iter().filter(|r|r.kind==MobKind::Cow).count(),3);
            app.world.set_farm_records(&records).unwrap();
            let encoded=crate::save::game_to_bytes(&app.world,None,&HashMap::new());
            let reloaded=crate::save::game_from_bytes(&encoded).unwrap();
            let cows:Vec<_>=reloaded.world.farm_records().iter().copied()
                .filter(|r|r.kind==MobKind::Cow).collect();
            assert_eq!(cows.len(),3);
            assert_eq!(cows.iter().filter(|r|r.juvenile_ticks>0).count(),1);
            println!("espera {wait} ticks; 1+1 baldes de leite, 2 trigos, 0 cria atrás do portão fechado, 1 cria {} ticks após abrir",found.unwrap());
        }
    }

    #[test]
    fn dot_vacas_uso_da_cabeca_visivel_respeita_vidro_alcance_e_outra_entidade() {
        let (mut app,_)=app_on_qa();
        let seed=fixture::SEED;
        app.world=World::new(seed);
        app.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::from_world(8,8)));
        let cow=Mob::new(MobKind::Cow,Vec3::new(8.5,120.,8.5),111);
        app.mobs=vec![cow];
        let target=Vec3::new(8.5,121.0,7.8);
        app.player.pos=Vec3::new(10.2,120.,7.8);
        aim(&mut app,target);
        assert!(nearest_mob_hit(&app.mobs,app.player.eye(),app.player.look_dir(),4.).is_none());
        assert!(crate::mob_model::ray_hit_cow_visible(&app.mobs[0],app.player.eye(),app.player.look_dir(),4.,app.start.elapsed().as_secs_f32()).is_some());
        let block=IVec3::new(9,121,7);
        app.world.set_block_quiet(block,crate::block::GLASS);
        click(&mut app);
        assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_BUCKET);
        app.world.set_block_quiet(block,crate::block::AIR);
        app.mobs.push(Mob::new(MobKind::Sheep,Vec3::new(9.5,120.2,7.8),113));
        assert_eq!(nearest_mob_hit(&app.mobs,app.player.eye(),app.player.look_dir(),4.).unwrap().0,1);
        click(&mut app);
        assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_BUCKET);
        app.mobs.pop();
        app.player.pos.x=13.2;
        aim(&mut app,target);
        click(&mut app);
        assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_BUCKET);
        app.player.pos.x=10.2;
        aim(&mut app,target);
        click(&mut app);
        assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_MILK_BUCKET);
        app.survival.inventory.selected=1;
        click(&mut app);
        assert_eq!(app.survival.inventory.count_item(ITEM_WHEAT),7);
        assert!(matches!(app.mobs[0].breeding,crate::breeding::AnimalAge::InLove {..}));
    }
}

#[cfg(test)]
mod dot_espada_java_render {
    use super::*;
    use crate::item::ITEM_IRON_SWORD;

    #[test]
    fn mao_direita_draw_usa_pose_java_ao_equipar_e_golpear() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_IRON_SWORD, 1));
        app.survival.inventory.selected = 0;
        let sprite = &crate::viewmodel::sprite_atlas().itens[&ITEM_IRON_SWORD];
        assert!(sprite.ponto_cabo.is_some());
        let mut segurou = false;
        for i in 0..=23 {
            if i == 4 { app.viewmodel.trigger_swing(); }
            let (vertices, projection) = app.viewmodel_vertices(16.0 / 9.0, 0.0);
            let blade: Vec<_> = vertices.iter().filter(|v| v.tile == sprite.camada).collect();
            assert_eq!(blade.len(), 6 * sprite.malha.len());
            assert_eq!(vertices.len(), blade.len() + 36, "mão ocupa um único cubo");
            assert!(blade.iter().any(|v| {
                let [x,y,z] = v.position;
                let px = x * projection.mvp[0][0] / -z;
                let py = y * projection.mvp[1][1] / -z;
                z < -0.05 && px.abs() < 1. && py.abs() < 1.
            }), "espada precisa permanecer parcialmente visível no golpe {i}");
            if !app.viewmodel.is_swinging() {
                // No Java, a face da lâmina gira em profundidade. A
                // versão anterior olhava de frente (normal +Z).
                assert!(blade.iter().any(|v| v.normal[0].abs() > 0.98 && v.normal[2].abs() < 0.035));
                segurou = true;
            }
            app.viewmodel.update(1./60., 0., true);
        }
        assert!(segurou);
    }
}

#[cfg(test)]
#[test]
fn dot_xp_do_dragao_cai_e_e_coletado_acima_da_ilha() {
    let mut app = App::build(AudioEngine::silent_for_test);
    app.world = World::new_dimension(91, Dimension::Final);
    app.world.generate_area(ChunkPos::from_world(0, 0), 1);
    let death_pos = crate::endgame::DragonBoss::new().pos;
    app.on_dragon_death(death_pos);
    assert!(app.endgame.boss_defeated && app.endgame.exit_portal_built);
    assert_eq!(app.orbs.iter().map(|o| o.amount).sum::<u32>(), crate::endgame::DRAGON_XP);
    let mut collected = 0;
    let base = crate::endgame::FINAL_ISLAND_TOP_Y as f32;
    let player = Vec3::new(0.5, base + 3.0, 0.5);
    for tick in 0..300 {
        for orb in &app.orbs {
            assert!(orb.pos.y > base, "orbe debaixo da ilha no tick {tick}: {}", orb.pos.y);
        }
        collected += update_xp_orbs(&mut app.orbs, &app.world, player, 0.05);
        if app.orbs.is_empty() { break; }
    }
    assert_eq!(collected, crate::endgame::DRAGON_XP);
    assert!(app.orbs.is_empty());
    eprintln!("Total coletado acima da ilha: {collected} XP");
}

#[cfg(test)]
#[test]
fn dot_xp_do_dragao_e_inventario_passam_pelo_portal_de_saida() {
    let seed = 91;
    let mut app = App::build(AudioEngine::silent_for_test);
    app.base_seed = seed;
    app.world = World::new_dimension(seed, Dimension::Final);
    app.world.generate_area(ChunkPos::new(0, 0), 1);
    app.inactive.clear();
    let (x, y, z) = crate::generation::find_dry_spawn(seed).unwrap();
    app.spawn = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
    app.player = Player::new(Vec3::new(1.5, 161.0, 2.5));
    app.fall_peak_y = app.player.pos.y;
    app.survival = SurvivalState::new();
    app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, crate::item::ITEM_IRON_INGOT, 7));
    app.screen = ShellScreen::Playing;
    app.on_dragon_death(crate::endgame::DragonBoss::new().pos);
    assert!(!player_in_final_portal(&app.world, app.player.pos));
    for _ in 0..160 {
        app.update(0.05);
        if app.survival.experience.level > 0 { break; }
    }
    let xp = app.survival.experience.clone();
    assert!(xp.level > 0, "precisa coletar XP parado no anel antes de entrar");
    app.keys.insert(KeyCode::KeyW);
    for _ in 0..60 {
        app.update(0.05);
        if app.world.dimension == Dimension::Overworld { break; }
    }
    assert_eq!(app.world.dimension, Dimension::Overworld);
    assert_eq!(app.player.pos, app.spawn);
    assert!(app.survival.experience.level >= xp.level);
    assert_eq!(app.survival.inventory.count_item(crate::item::ITEM_IRON_INGOT), 7);
    let end = app.inactive_mut(Dimension::Final);
    assert!(end.endgame.boss_defeated && end.endgame.exit_portal_built);
    assert!(end.endgame.boss.is_none());
    eprintln!("Coletou XP (nível {}) e retornou com os sete ferros.", xp.level);
}

#[cfg(test)]
mod tests_cristal_flecha_real {
    use super::*;
    use crate::block::{AIR, END_CRYSTAL};
    use crate::endgame::crystal_positions;
    use crate::item::{ITEM_ARROW, ITEM_BOW};

    const SEED: u64 = 91;
    const DT: f32 = 0.05;

    fn aim(app: &mut App, dir: Vec3) {
        app.player.yaw = (-dir.x).atan2(-dir.z);
        app.player.pitch = dir.y.atan2((dir.x * dir.x + dir.z * dir.z).sqrt());
    }

    fn line_of_shot(world: &World, eye: Vec3, target: IVec3) -> Option<Vec3> {
        let diff = Vec3::new(
            target.x as f32 + 0.5,
            target.y as f32 + 0.5,
            target.z as f32 + 0.5,
        ) - eye;
        let velocity = |t: f32| diff * t.recip() + Vec3::new(0., 6. * (t + DT), 0.);
        // Encontra o ramo direto do arco de carga completa (30 blocos/s).
        let n = (6..=400).find(|i| velocity(*i as f32 * 0.01).length() <= 30.)?;
        let (mut lo, mut hi) = ((n - 1) as f32 * 0.01, n as f32 * 0.01);
        for _ in 0..16 {
            let m = (lo + hi) * 0.5;
            if velocity(m).length() > 30. {
                lo = m;
            } else {
                hi = m;
            }
        }
        let dir = velocity(hi).normalized();
        let mut p = eye;
        let mut v = dir * 30.;
        // Confirma previamente a caixa sólida realmente interceptada;
        // não presume que a parábola acerta nem que o pilar está livre.
        for _ in 0..100 {
            v.y -= 12. * DT;
            let delta = v * DT;
            if let Some(h) = crate::raycast::raycast_collision(world, p, delta, delta.length()) {
                return (h.block == target).then_some(dir);
            }
            p = p + delta;
        }
        None
    }

    fn fire(app: &mut App, dir: Vec3) {
        aim(app, dir);
        app.use_right(true);
        assert!(app.bow_draw.is_drawing());
        app.bow_draw
            .advance(1., &app.survival.inventory, GameMode::Survival);
        let arrow = app
            .bow_draw
            .release(
                &mut app.survival.inventory,
                GameMode::Survival,
                app.player.eye(),
                app.player.look_dir(),
            )
            .expect("mesma soltura do botão direito");
        assert!(arrow.recoverable);
        app.endgame.projectiles.push(arrow);
    }

    fn wait_clear_crystal_lane(app: &mut App, dir: Vec3) {
        // O chefe pode interceptar legitimamente uma flecha que foi
        // mirada no cristal. Só dispare no mesmo corredor após ele passar.
        for _ in 0..61 {
            let mut boss = app.endgame.boss.unwrap();
            let mut p = app.player.eye();
            let mut v = dir * 30.;
            let hit = (0..120).find_map(|_| {
                update_dragon(&mut boss, 0, app.player.pos, false, DT);
                v.y -= 12. * DT;
                let delta = v * DT;
                let len = delta.length();
                let direction = delta.normalized();
                let block = crate::raycast::raycast_collision(&app.world, p, direction, len);
                if ray_hit_aabb(boss.aabb(), p, direction, len)
                    .is_some_and(|d| block.is_none_or(|b| d < b.distance))
                {
                    return Some(true);
                }
                p = p + delta;
                block.map(|_| false)
            });
            if hit != Some(true) { return; }
            app.update(DT);
        }
        panic!("o corredor para o cristal não ficou livre neste recorte");
    }

    fn finish_shot(app: &mut App) {
        for _ in 0..120 {
            app.update(DT);
            if !app
                .endgame
                .projectiles
                .iter()
                .any(|p| p.kind == ProjectileKind::PlayerArrow)
            {
                return;
            }
        }
        panic!("flecha não terminou no prazo físico");
    }

    #[test]
    fn ultimo_cristal_natural_acertado_pela_flecha_para_a_cura() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.base_seed = SEED;
        app.world = World::new_dimension(SEED, Dimension::Final);
        app.world.generate_area(ChunkPos::new(1, 0), 3);
        app.player = Player::new(FINAL_ARRIVAL);
        app.fall_peak_y = FINAL_ARRIVAL.y;
        app.screen = ShellScreen::Playing;
        app.settings.difficulty = crate::shell::Difficulty::Peaceful;
        app.survival = SurvivalState::new();
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_BOW, 1));
        app.survival.inventory.slots[1] = Some(ItemStack::new(&app.items, ITEM_ARROW, 2));
        let before_wear = app.survival.inventory.held().unwrap().durability;
        let targets = crystal_positions();
        let (idx, crystal, dir) = targets
            .into_iter()
            .enumerate()
            .find_map(|(i, c)| line_of_shot(&app.world, app.player.eye(), c).map(|d| (i, c, d)))
            .expect("um cristal alcançável desde o piso inicial natural");
        assert_eq!(app.world.get_block(crystal), END_CRYSTAL);

        // Bancada de etapa final: os outros nove já cairam, sem mudar
        // o alvo, o pilar, a plataforma nem a geometria do tiro.
        for (i, c) in targets.into_iter().enumerate() {
            if i != idx {
                app.world.set_block_quiet(c, AIR);
                app.endgame.break_crystal(i);
            }
        }
        app.endgame.ensure_boss();
        app.endgame.boss.as_mut().unwrap().health = 80.0;
        for _ in 0..120 {
            app.update(DT);
            if app.endgame.boss.as_ref().unwrap().health > 80.0 { break; }
        }
        assert_eq!(app.endgame.crystal_link.linked(), Some(idx));
        assert_eq!(app.endgame.boss.as_ref().unwrap().health, 81.0);
        wait_clear_crystal_lane(&mut app, dir);
        fire(&mut app, dir);
        finish_shot(&mut app);
        let health = app.endgame.boss.as_ref().unwrap().health;
        let arrow_drops = app
            .drops
            .iter()
            .filter(|d| d.stack.item == ITEM_ARROW)
            .count();
        eprintln!("tiro do piso {:?} no cristal {idx} {crystal:?}: bloco={:?} vivos={} flechas no chão={arrow_drops}",app.player.pos,app.world.get_block(crystal),app.endgame.crystals_alive());
        assert_eq!(app.world.get_block(crystal), AIR);
        assert_eq!(app.endgame.crystals_alive(), 0);
        assert_eq!(arrow_drops, 0);
        assert_eq!(app.survival.inventory.count_item(ITEM_ARROW), 1);
        assert_eq!(
            app.survival.inventory.held().unwrap().durability,
            before_wear.map(|n| n - 1)
        );
        for _ in 0..10 {
            app.update(DT);
        }
        assert_eq!(app.endgame.boss.as_ref().unwrap().health, health);
        assert!(!app.endgame.exit_portal_built);

        wait_clear_crystal_lane(&mut app, dir);
        fire(&mut app, dir); // mesma mira, mas o cristal não está mais lá
        finish_shot(&mut app);
        assert_eq!(app.world.get_block(crystal), AIR);
        assert_eq!(app.endgame.crystals_alive(), 0);
        assert_eq!(app.endgame.boss.as_ref().unwrap().health, health);
        let extras = save::SaveExtras {
            furnaces: &app.furnaces,
            chests: &app.chests,
            button_timers: &HashMap::new(),
            enchanting: &app.enchanting,
            anvils: &app.anvils,
            tech: None,
            village: None,
            endgame: Some(&app.endgame),
            structures: None,
            brewing: None,
            wither: None,
            beacons: None,
        };
        let bytes = save::game_to_bytes_dimensions(SEED, &app.world, None, &extras, &[]);
        let back = save::game_from_bytes(&bytes).expect("reabre no codec existente");
        assert_eq!(back.world.dimension, Dimension::Final);
        assert_eq!(back.world.get_block(crystal), AIR);
        assert_eq!(back.endgame.crystals_alive(), 0);
        assert!(!back.endgame.exit_portal_built);
    }

    #[test]
    fn golpe_de_espada_abre_saida_no_checkpoint_do_mergulho() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.base_seed = SEED;
        app.world = World::new_dimension(SEED, Dimension::Final);
        app.world.generate_area(ChunkPos::new(1, 0), 3);
        app.player = Player::new(FINAL_ARRIVAL);
        app.fall_peak_y = FINAL_ARRIVAL.y;
        app.screen = ShellScreen::Playing;
        app.survival = SurvivalState::new();
        app.survival.inventory.slots[0] =
            Some(ItemStack::new(&app.items, crate::item::ITEM_IRON_SWORD, 1));
        for (i, p) in crystal_positions().into_iter().enumerate() {
            app.world.set_block_quiet(p, AIR);
            app.endgame.break_crystal(i);
        }
        assert!(!player_in_final_portal(
            &app.world,
            Vec3::new(1.5, 161., 0.5)
        ));
        app.endgame.ensure_boss();
        let boss = app.endgame.boss.as_mut().unwrap();
        boss.phase = crate::endgame::DragonPhase::Dive;
        boss.phase_timer = 4.;
        boss.pos = app.player.eye() + Vec3::new(-5.5, 0., 0.);
        boss.vel = Vec3::ZERO;
        boss.health = 10.;
        // Checkpoint de uma luta em andamento: boss ferido em alcance,
        // sem fabricar um kill nem chamar o construtor da saída.
        let pos = boss.pos;
        let eye = app.player.eye();
        aim(&mut app, pos - eye);
        assert!(app.attack_tick());
        assert!((app.endgame.boss.as_ref().unwrap().health - 4.).abs() < 1e-3);
        assert!(!app.endgame.exit_portal_built);
        // Isola o checkpoint: sem simular o voo seguinte, avança só
        // o cooldown pelo mesmo ciclo de quebra/clique da casca.
        assert!(!app.attack_tick(), "o cooldown impede golpe duplicado");
        for _ in 0..10 {
            app.break_tick(DT);
        }
        assert!(app.attack_tick());
        assert!(app.endgame.boss_defeated && app.endgame.boss.is_none());
        assert!(app.endgame.exit_portal_built);
        assert!(player_in_final_portal(
            &app.world,
            Vec3::new(1.5, 161., 0.5)
        ));
    }
}



#[cfg(test)]
mod tests_dragao_flecha_real {
    use super::*;
    use crate::endgame::{DragonPhase, DRAGON_MAX_HEALTH};
    use crate::item::{ITEM_ARROW, ITEM_BOW};

    const DT: f32 = 0.05;

    fn shot_at_flying_boss(app: &App) -> (Vec3, usize) {
        let player = app.player.pos;
        let eye = app.player.eye();
        let initial = app.endgame.boss.unwrap();
        let mut target = initial;
        // Calcula uma mira alcançável, sem tocar no chefe do App.
        for step in 1..=60 {
            update_dragon(&mut target, 0, player, false, DT);
            let t = step as f32 * DT;
            let estimate = (target.pos - eye) * t.recip() + Vec3::new(0., 6. * (t + DT), 0.);
            if (estimate.length() - 30.).abs() > 4. {
                continue;
            }
            let dir = estimate.normalized();
            let (mut pos, mut vel, mut moving) = (eye, dir * 30., initial);
            for frame in 1..=60 {
                update_dragon(&mut moving, 0, player, false, DT);
                vel.y -= 12. * DT;
                let delta = vel * DT;
                let len = delta.length();
                let block = crate::raycast::raycast_collision(&app.world, pos, delta, len);
                let hit = ray_hit_aabb(moving.aabb(), pos, delta.normalized(), len);
                if let Some(distance) = hit.filter(|&d| block.is_none_or(|wall| d < wall.distance))
                {
                    assert!(distance <= len);
                    assert_eq!(moving.phase, DragonPhase::Circle);
                    return (dir, frame);
                }
                if block.is_some() {
                    break;
                }
                pos = pos + delta;
            }
        }
        panic!("nenhum tiro direto da plataforma cruza o chefe no voo circular");
    }

    fn fire_from_platform(app: &mut App) -> usize {
        let (d, steps) = shot_at_flying_boss(app);
        app.player.yaw = (-d.x).atan2(-d.z);
        app.player.pitch = d.y.atan2((d.x * d.x + d.z * d.z).sqrt());
        app.use_right(true);
        assert!(app.bow_draw.is_drawing());
        app.bow_draw
            .advance(1., &app.survival.inventory, GameMode::Survival);
        let arrow = app
            .bow_draw
            .release(
                &mut app.survival.inventory,
                GameMode::Survival,
                app.player.eye(),
                app.player.look_dir(),
            )
            .expect("soltura normal do arco");
        assert_eq!(arrow.damage, 9.);
        app.endgame.projectiles.push(arrow);
        for _ in 0..steps {
            app.update(DT);
        }
        steps
    }

    #[test]
    fn arco_real_da_plataforma_derruba_dragao_coleta_xp_e_retorna() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.base_seed = 91;
        // Instalar o End como ativo sem passar pelo portal não faz a
        // troca automática do slot do End criada no menu inicial.
        app.inactive.retain(|dimension| dimension.dimension != Dimension::Final);
        app.world = World::new_dimension(91, Dimension::Final);
        app.world.generate_area(ChunkPos::new(1, 0), 3);
        app.player = Player::new(FINAL_ARRIVAL);
        app.fall_peak_y = FINAL_ARRIVAL.y;
        app.screen = ShellScreen::Playing;
        app.settings.difficulty = crate::shell::Difficulty::Peaceful;
        app.survival = SurvivalState::new();
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_BOW, 1));
        app.survival.inventory.slots[1] = Some(ItemStack::new(&app.items, ITEM_ARROW, 2));
        app.update(DT); // nascimento e movimento normais do chefe
        assert_eq!(app.endgame.boss.unwrap().phase, DragonPhase::Circle);
        assert!(app.endgame.boss.unwrap().pos.y > 170.);
        let frames = fire_from_platform(&mut app);
        let boss = app.endgame.boss.unwrap();
        eprintln!("tiro cruza caixa aérea no passo {frames}; chefe em {:?}, vida={}; flecha ainda ativa={}",
            boss.pos,boss.health, app.endgame.projectiles.iter().any(|p|p.kind==ProjectileKind::PlayerArrow));
        assert_eq!(boss.health, DRAGON_MAX_HEALTH - 9.);
        assert!(!app
            .endgame
            .projectiles
            .iter()
            .any(|p| p.kind == ProjectileKind::PlayerArrow));
        assert!(!app.drops.iter().any(|d| d.stack.item == ITEM_ARROW));
        assert_eq!(app.survival.inventory.count_item(ITEM_ARROW), 1);

        // Segundo disparo, num checkpoint letal sem a cura. Mantém a
        // posição e o voo do chefe que se moveu na primeira rodada.
        for (index, crystal) in crate::endgame::crystal_positions().into_iter().enumerate() {
            app.world.set_block_quiet(crystal, crate::block::AIR);
            app.endgame.break_crystal(index);
        }
        app.endgame.boss.as_mut().unwrap().health = 9.;
        fire_from_platform(&mut app);
        assert_eq!(app.survival.inventory.count_item(ITEM_ARROW), 0);
        assert!(app.endgame.boss.is_none() && app.endgame.boss_defeated);
        assert!(!app
            .endgame
            .projectiles
            .iter()
            .any(|p| p.kind == ProjectileKind::PlayerArrow));
        assert!(!app.drops.iter().any(|d| d.stack.item == ITEM_ARROW));
        assert!(app.endgame.exit_portal_built);
        assert!(player_in_final_portal(
            &app.world,
            Vec3::new(1.5, 161., 0.5)
        ));

        let reward = app.orbs.iter().map(|o| o.amount).sum::<u32>();
        assert_eq!(reward, crate::endgame::DRAGON_XP);
        assert!(app.orbs.iter().all(|o| o.pos.y > crate::endgame::FINAL_ISLAND_TOP_Y as f32));

        // Avança apenas a posição até a borda observada no QA. Mantém o
        // mundo, orbes, HP, inventário e estado produzidos pelo disparo.
        let (x, y, z) = crate::generation::find_dry_spawn(91).expect("spawn seco");
        app.spawn = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
        app.player = Player::new(Vec3::new(1.5, 161., 2.5));
        app.fall_peak_y = app.player.pos.y;
        assert!(!player_in_final_portal(&app.world, app.player.pos));
        for _ in 0..160 {
            app.update(DT);
            if app.survival.experience.total > 0 { break; }
        }
        let xp = app.survival.experience.total;
        assert!(xp > 0, "o XP desta flecha precisa alcançar o jogador");
        let bow = app.survival.inventory.slots[0].expect("arco depois dos dois tiros");
        assert_eq!(bow.item, ITEM_BOW);
        app.keys.insert(KeyCode::KeyW);
        for _ in 0..60 {
            app.update(DT);
            if app.world.dimension == Dimension::Overworld { break; }
        }
        assert_eq!(app.world.dimension, Dimension::Overworld);
        assert_eq!(app.player.pos, app.spawn);
        assert!(app.survival.experience.total >= xp);
        assert_eq!(app.survival.inventory.slots[0], Some(bow));
        assert_eq!(app.survival.inventory.count_item(ITEM_ARROW), 0);
        let mut states = app.inactive.iter().filter(|d| d.dimension == Dimension::Final);
        let remaining = states.next().expect("o End foi arquivado na troca");
        assert!(states.next().is_none(), "o End só deve ocupar um slot");
        assert!(remaining.endgame.boss_defeated && remaining.endgame.exit_portal_built);
        assert!(remaining.endgame.boss.is_none());
        eprintln!("Última flecha gerou {reward} XP; voltou com {} XP e o mesmo arco.", app.survival.experience.total);
    }
}


#[cfg(test)]
#[test]
fn dot_pouso_dragao_espada_passa_e_flecha_volta_sem_dano() {
    use crate::endgame::{DragonBoss, DragonPhase};
    use crate::item::{ITEM_ARROW, ITEM_BOW, ITEM_IRON_SWORD};
    let mut app = App::build(AudioEngine::silent_for_test);
    app.base_seed = 91;
    app.inactive.clear();
    app.world = World::new_dimension(91, Dimension::Final);
    app.world.generate_area(ChunkPos::new(0, 0), 1);
    let x = 0;
    let z = 4;
    let surface = (145..=165).rev()
        .find(|&y| app.world.is_solid(IVec3::new(x, y, z))).unwrap();
    app.player = Player::new(Vec3::new(0.5, (surface + 1) as f32, 4.5));
    app.fall_peak_y = app.player.pos.y;
    app.screen = ShellScreen::Playing;
    app.settings.difficulty = crate::shell::Difficulty::Peaceful;
    app.endgame.crystal_mask = 0;
    app.survival = SurvivalState::new();
    app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_BOW, 1));
    app.survival.inventory.slots[1] = Some(ItemStack::new(&app.items, ITEM_ARROW, 1));
    app.survival.inventory.slots[2] = Some(ItemStack::new(&app.items, ITEM_IRON_SWORD, 1));
    let mut boss = DragonBoss::new();
    boss.health = 100.0;
    app.endgame.boss = Some(boss);
    for _ in 0..800 {
        app.update(0.05);
        if app.endgame.boss.unwrap().phase == DragonPhase::Perched { break; }
    }
    let boss = app.endgame.boss.unwrap();
    assert_eq!(boss.phase, DragonPhase::Perched);
    let aim = boss.pos - app.player.eye();
    app.player.yaw = (-aim.x).atan2(-aim.z);
    app.player.pitch = aim.y.atan2((aim.x * aim.x + aim.z * aim.z).sqrt());
    app.use_right(true);
    assert!(app.bow_draw.is_drawing());
    app.bow_draw.advance(1., &app.survival.inventory, GameMode::Survival);
    let arrow = app.bow_draw.release(&mut app.survival.inventory, GameMode::Survival,
        app.player.eye(), app.player.look_dir()).expect("soltura real do arco");
    app.endgame.projectiles.push(arrow);
    let mut reverted = false;
    for _ in 0..8 {
        app.update(0.05);
        reverted |= app.endgame.projectiles.iter()
            .any(|p| p.kind == ProjectileKind::PlayerArrow && p.vel.z > 0.);
    }
    assert!(reverted, "a flecha tem que voltar ao encostar na caixa do dragão");
    assert_eq!(app.endgame.boss.unwrap().health, 100.0);
    app.survival.inventory.selected = 2;
    assert!(app.attack_tick(), "espada deve acertar a partir do chão natural");
    assert_eq!(app.endgame.boss.unwrap().health, 94.0);
    eprintln!("Pouso natural; flecha em 0 dano, espada em 6 dano.");
}

#[cfg(test)]
mod tests_sopro_dragao {
    use super::*;
    use crate::breath::BreathSource;
    use crate::endgame::{DragonBoss, DragonPhase};
    use crate::item::ITEM_DRAGON_BREATH;

    fn arena() -> App {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.base_seed = 91;
        app.inactive.clear();
        app.world = World::new_dimension(91, Dimension::Final);
        app.world.generate_area(ChunkPos::new(3, 0), 3);
        app.player = Player::new(FINAL_ARRIVAL);
        app.fall_peak_y = FINAL_ARRIVAL.y;
        app.screen = ShellScreen::Playing;
        app.settings.difficulty = crate::shell::Difficulty::Normal;
        app.survival = SurvivalState::new();
        app.endgame.boss_defeated = true;
        app
    }

    #[test]
    fn impacto_aereo_sem_dano_imediato_e_frascos_empilhados() {
        let mut app = arena();
        let at = app.player.pos;
        app.endgame.projectiles.push(Projectile::new(ProjectileKind::DragonFireball,
            at + Vec3::new(-1., 0.9, 0.), Vec3::new(17., 0., 0.), 0.));
        app.update(0.05);
        assert!(app.survival.health == 20.0 && app.player.knockback == Vec3::ZERO);
        let cloud = app.endgame.dragon_breath.clouds().next().expect("impacto cria área");
        assert_eq!(cloud.source, BreathSource::Fireball);
        assert_eq!(cloud.age(), 0);
        assert_eq!(cloud.radius(), 3.0);
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_GLASS_BOTTLE, 2));
        // Olha para longe: alcance é por caixa, não pela mira.
        app.player.pitch = 1.45;
        app.use_right(true);
        assert_eq!(app.survival.inventory.count_item(ITEM_GLASS_BOTTLE), 1);
        assert_eq!(app.survival.inventory.count_item(ITEM_DRAGON_BREATH), 1);
        assert_eq!(app.endgame.dragon_breath.clouds().next().unwrap().radius(), 2.5);
        app.use_right(true);
        assert_eq!(app.survival.inventory.slots[0].unwrap().item, ITEM_DRAGON_BREATH);
        assert_eq!(app.survival.inventory.count_item(ITEM_DRAGON_BREATH), 2);
        for _ in 0..19 { app.update(0.05); }
        assert_eq!(app.survival.health, 20.0);
        app.update(0.05);
        assert_eq!(app.survival.health, 14.0);
        assert_eq!(app.player.knockback, Vec3::ZERO);
    }

    #[test]
    fn parede_recebe_nuvem_do_dragao_mas_nao_do_blaze() {
        let mut app = arena();
        let solid = IVec3::new(60, 164, 5);
        app.world.set_block_quiet(solid, crate::block::STONE);
        for kind in [ProjectileKind::DragonFireball, ProjectileKind::BlazeFireball] {
            app.endgame.projectiles.push(Projectile::new(kind, Vec3::new(59.5, 164.5, 5.5),
                Vec3::new(18., 0., 0.), 0.));
            app.update(0.05);
        }
        assert_eq!(app.endgame.dragon_breath.clouds().count(), 1);
        assert_eq!(app.survival.health, 20.0);
    }

    #[test]
    fn pouso_gera_sopro_ancorado_e_decolagem_limpa_so_essa_origem() {
        let mut app = arena();
        app.endgame.boss_defeated = false;
        app.endgame.crystal_mask = 0;
        let mut boss = DragonBoss::new();
        boss.pos = Vec3::new(0.5, 165., 0.5);
        boss.phase = DragonPhase::Perched;
        boss.phase_timer = 10.0;
        boss.yaw = 0.;
        app.endgame.boss = Some(boss);
        for _ in 0..9 { app.update(0.05); }
        assert_eq!(app.endgame.dragon_breath.clouds().count(), 0);
        for _ in 0..2 { app.update(0.05); }
        let cloud = app.endgame.dragon_breath.clouds().next().expect("sopro após aquecer");
        assert_eq!(cloud.source, BreathSource::PerchedFlame);
        assert_eq!(cloud.radius(), 5.0);
        let below = (cloud.pos - Vec3::new(0., 0.01, 0.)).block_pos();
        assert!(app.world.is_solid(below));
        app.endgame.dragon_breath.emit(BreathSource::Fireball, Vec3::new(53.,162.,0.));
        app.endgame.boss.as_mut().unwrap().phase_timer = 0.01;
        app.update(0.05);
        assert_eq!(app.endgame.boss.unwrap().phase, DragonPhase::Circle);
        let clouds: Vec<_> = app.endgame.dragon_breath.clouds().map(|c| c.source).collect();
        assert_eq!(clouds, vec![BreathSource::Fireball]);
    }
}

#[cfg(test)]
#[test]
fn dot_cristal_vinculado_perde_dez_hp_so_uma_vez() {
    let mut app = App::build(AudioEngine::silent_for_test);
    app.base_seed = 91;
    app.world = World::new_dimension(91, Dimension::Final);
    app.world.generate_area(ChunkPos::new(0,0), 3);
    app.player = Player::new(FINAL_ARRIVAL);
    let targets = crate::endgame::crystal_positions();
    let p = targets[0];
    let mut boss = crate::endgame::DragonBoss::new();
    boss.pos = Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5);
    boss.health = 80.0;
    for _ in 0..120 {
        app.endgame.crystal_link.advance(&boss, app.endgame.crystal_mask, 91, 0.05,
            |pos| app.world.get_block(pos) == crate::block::END_CRYSTAL);
        if app.endgame.crystal_link.linked().is_some() { break; }
    }
    assert_eq!(app.endgame.crystal_link.linked(), Some(0));
    app.endgame.boss = Some(boss);
    app.world.set_block_quiet(targets[1], crate::block::AIR);
    app.on_end_crystal_destroyed(targets[1]);
    assert_eq!(app.endgame.boss.unwrap().health, 80.0);
    app.world.set_block_quiet(p, crate::block::AIR);
    app.on_end_crystal_destroyed(p);
    assert_eq!(app.endgame.boss.unwrap().health, 70.0);
    app.on_end_crystal_destroyed(p);
    assert_eq!(app.endgame.boss.unwrap().health, 70.0);
    assert!(app.endgame.crystal_link.linked().is_none());
}

#[cfg(test)]
mod tests_gateway_jogavel {
    use super::*;
    use crate::save::{PlayerSave, SaveExtras};
    use crate::block::{AIR, END_GATEWAY, FINAL_PORTAL, STONE, VOID_STONE};
    use crate::endgame::EndGatewayPair;

    fn arena() -> App {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.base_seed = 91;
        app.inactive.clear();
        app.world = World::new_dimension(91, Dimension::Final);
        app.world.generate_area(ChunkPos::new(0, 0), 1);
        app.player = Player::new(FINAL_ARRIVAL);
        app.player.flying = false;
        app.fall_peak_y = FINAL_ARRIVAL.y;
        app.screen = ShellScreen::Playing;
        app.settings.difficulty = crate::shell::Difficulty::Peaceful;
        app.survival = SurvivalState::new();
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_ENDER_PEARL, 5));
        app
    }

    fn aim_next_to(app: &mut App, at: IVec3) {
        // Uma ponte do jogador termina dois blocos antes da abertura.
        let foot = at + IVec3::new(-3, -1, 0);
        app.world.ensure_chunk(ChunkPos::from_world(foot.x, foot.z));
        app.world.set_block_quiet(foot + IVec3::new(0, -1, 0), STONE);
        app.player.pos = Vec3::new(foot.x as f32 + 0.5, foot.y as f32, foot.z as f32 + 0.5);
        app.player.vel = Vec3::ZERO;
        app.fall_peak_y = app.player.pos.y;
        app.player.yaw = -std::f32::consts::FRAC_PI_2;
        app.player.pitch = -0.07;
    }

    fn throw_from_bridge(app: &mut App, at: IVec3) {
        aim_next_to(app, at);
        app.use_right(true);
        assert_eq!(app.endgame.projectiles.len(), 1);
        for _ in 0..5 { app.update(0.05); }
        assert!(app.endgame.projectiles.is_empty());
    }

    #[test]
    fn vitoria_e_perola_abrem_ida_e_volta_no_mesmo_end() {
        let mut app = arena();
        let pair = EndGatewayPair::for_seed(app.world.seed);
        app.ensure_inner_gateway();
        assert_eq!(app.world.get_block(pair.inner), AIR);
        app.on_dragon_death(Vec3::new(0.5, 170., 0.5));
        assert_eq!(app.world.get_block(pair.inner), END_GATEWAY);
        let portal = IVec3::new(1, crate::endgame::FINAL_ISLAND_TOP_Y + 1, 0);
        assert_eq!(app.world.get_block(portal), FINAL_PORTAL);
        let hp = app.survival.health;
        throw_from_bridge(&mut app, pair.inner);
        assert_eq!(app.world.dimension, Dimension::Final);
        assert!((app.player.pos.x - pair.outer_landing.x as f32).abs() <= 6.);
        assert!((app.player.pos.z - pair.outer_landing.z as f32).abs() <= 6.);
        assert_eq!(app.world.get_block(app.player.pos.block_pos() + IVec3::new(0,-1,0)), VOID_STONE);
        assert_eq!(app.world.get_block(pair.outer), END_GATEWAY);
        assert_eq!(app.survival.health, hp);
        assert_eq!(app.survival.inventory.count_item(ITEM_ENDER_PEARL), 4);
        let p = app.player.pos;
        app.try_end_gateway(pair.outer);
        assert_eq!(app.player.pos, p, "recarga de 40 ticks");
        for _ in 0..38 { app.update(0.05); }
        assert_eq!(app.endgame.gateway_cooldown, 0.);
        throw_from_bridge(&mut app, pair.outer);
        assert!((app.player.pos.x - pair.inner_landing.x as f32).abs() <= 6.);
        assert!((app.player.pos.z - pair.inner_landing.z as f32).abs() <= 6.);
        assert_eq!(app.world.dimension, Dimension::Final);
        assert_eq!(app.world.get_block(portal), FINAL_PORTAL);
        assert_eq!(app.survival.inventory.count_item(ITEM_ENDER_PEARL), 3);
    }

    #[test]
    fn parede_na_frente_e_bloco_aleatorio_nao_abrem_passagem() {
        let mut app = arena();
        let pair = EndGatewayPair::for_seed(app.world.seed);
        app.on_dragon_death(Vec3::new(0.5, 170., 0.5));
        app.world.set_block_quiet(pair.inner + IVec3::new(-1,0,0), STONE);
        throw_from_bridge(&mut app, pair.inner);
        assert!((app.player.pos.x - pair.inner.x as f32).abs() < 4.);
        assert_eq!(app.world.get_block(pair.outer), AIR);
        let fake = IVec3::new(4, 169, 7);
        app.world.set_block_quiet(fake, END_GATEWAY);
        let before = app.player.pos;
        app.try_end_gateway(fake);
        assert_eq!(app.player.pos, before);
    }

    #[test]
    fn reabre_save_existente_e_persiste_os_dois_blocos() {
        let mut app = arena();
        let pair = EndGatewayPair::for_seed(app.world.seed);
        let temp = std::env::temp_dir().join(format!("techcraft-gateway-{}.dvxl", std::process::id()));
        let save_to = |app: &App| {
            let extras = SaveExtras {
                furnaces: &app.furnaces, chests: &app.chests, button_timers: &HashMap::new(),
                enchanting: &app.enchanting, anvils: &app.anvils, tech: None, village: None,
                endgame: Some(&app.endgame), structures: None, brewing: None, wither: None,
                beacons: None,
            };
            let p = PlayerSave::new(app.player.pos, app.player.yaw, app.player.pitch,
                app.spawn, app.survival.clone());
            std::fs::write(&temp, crate::save::game_to_bytes_dimensions(
                app.base_seed, &app.world, Some(&p), &extras, &[],
            )).unwrap();
        };
        // Formato atual gravado por uma versão que ainda não tinha gateway.
        app.endgame.boss_defeated = true;
        app.endgame.exit_portal_built = true;
        assert_eq!(app.world.get_block(pair.inner), AIR);
        save_to(&app);
        app.load_save_from(&temp).unwrap();
        assert_eq!(app.world.get_block(pair.inner), END_GATEWAY);
        throw_from_bridge(&mut app, pair.inner);
        save_to(&app);
        app.load_save_from(&temp).unwrap();
        std::fs::remove_file(&temp).unwrap();
        assert_eq!(EndGatewayPair::for_seed(app.world.seed), pair);
        assert_eq!(app.world.get_block(pair.inner), END_GATEWAY);
        assert_eq!(app.world.get_block(pair.outer), END_GATEWAY);
        throw_from_bridge(&mut app, pair.outer);
        assert!((app.player.pos.x - pair.inner_landing.x as f32).abs() <= 6.);
    }
}

#[cfg(test)]
mod dot_moldura_navio_app {
    use super::*;
    use crate::block::{AIR,PURPUR_BLOCK};
    use crate::item_frame::{FrameState,ItemFrame};

    #[test]
    fn navio_primeiro_abre_no_jogo_preserva_mundos_antigos_e_nao_recria_elitro() {
        use crate::end_city::BakedPiece;
        use crate::end_city_scene::{find_foundation,QaCity};
        use crate::endgame::{activate_outer_island_chests,outer_island_chest_positions};
        use crate::save::end_city_profile::{CityProfile,QA_CITY_SLUG};
        use crate::vanilla_structure::{Template,TemplateCell,TemplateState};

        let seed=19;
        let mut normal=World::new_dimension(seed,Dimension::Final);
        let legacy=outer_island_chest_positions(normal.seed)[0];
        let legacy_at=ChunkPos::from_world(legacy.x,legacy.z);
        normal.ensure_chunk(legacy_at).edited=true;
        let items=ItemRegistry::new();
        let mut old_chests=HashMap::new();
        let near=Vec3::new(legacy.x as f32+0.5,legacy.y as f32,legacy.z as f32+0.5);
        assert_eq!(activate_outer_island_chests(normal.seed,&normal,&mut old_chests,
            &mut Default::default(),&items,near),1);
        assert!(old_chests[&legacy].slots.iter().flatten().any(|s|s.item==ITEM_ELYTRA));

        // Corredor, moldura e dois baús de um molde local sintético.
        let origin=IVec3::new(8,199,8);
        let piece=Template {
            size:[4,3,5],
            palette:vec![
                TemplateState {name:"minecraft:purpur_block".into(),properties:Default::default()},
                TemplateState {name:"minecraft:chest".into(),properties:[("facing".into(),"north".into()),("type".into(),"single".into())].into()},
                TemplateState {name:"minecraft:structure_block".into(),properties:[("mode".into(),"data".into())].into()},
            ],
            cells:vec![
                TemplateCell {pos:[0,1,1],state:2,marker:Some("Elytra".into())},
                TemplateCell {pos:[0,1,0],state:0,marker:None},
                TemplateCell {pos:[2,1,0],state:2,marker:Some("Chest".into())},
                TemplateCell {pos:[3,1,0],state:2,marker:Some("Chest".into())},
                TemplateCell {pos:[2,0,0],state:1,marker:None},
                TemplateCell {pos:[3,0,0],state:1,marker:None},
            ],
            banners:Default::default(),entities:vec![],
        };
        let catalog=std::collections::BTreeMap::from([("ship".into(),std::array::from_fn(|_|BakedPiece::compile(&piece).unwrap()))]);
        let foundation=(0..8).find_map(|island|find_foundation(normal.seed,island,[1,1])).unwrap();
        let mut city=QaCity::new(normal.seed,foundation);
        city.use_ship_rewards_only();
        assert!(city.chunk_index().worker_plan().to_persisted_bytes().is_err(),"sem navio, não oculta o original");
        assert!(city.add(&catalog,"ship",0,origin,true));
        for z in 1..=4 { city.add_fixture_block(origin+IVec3::new(0,-1,z),PURPUR_BLOCK); }
        let plan=city.chunk_index().worker_plan();
        let encoded=plan.to_persisted_bytes().unwrap();
        assert_eq!(&encoded[..4],b"ECP5");
        let fresh=plan.new_chunk(legacy_at);
        assert_eq!(fresh.get(legacy.x.rem_euclid(16),legacy.y,legacy.z.rem_euclid(16)),AIR);
        let frame=ItemFrame::from_ship_marker(origin+IVec3::new(0,1,1),0);
        let pos=Vec3::new(8.5,199.,11.5);
        let eyes=Player::new(pos).eye();
        let pitch=(frame.center().y-eyes.y).atan2(eyes.z-frame.center().z);
        let mut state=SurvivalState::new();
        state.mode=GameMode::Creative;
        let player=save::PlayerSave::new(pos,0.,pitch,pos,state);
        let end=EndgameState {boss_defeated:true,..Default::default()};
        let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras=save::SaveExtras { furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
            tech:None,village:None,endgame:Some(&end),structures:None,brewing:None,wither:None,beacons:None };
        let legacy_extras=save::SaveExtras { furnaces:&f,chests:&old_chests,button_timers:&t,enchanting:&e,anvils:&a,
            tech:None,village:None,endgame:Some(&end),structures:None,brewing:None,wither:None,beacons:None };
        let old_bytes=save::game_to_bytes_dimensions(seed,&normal,None,&legacy_extras,&[]);
        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("tc-navio-{}-{stamp}",std::process::id()));
        let worlds=root.join("mundos");
        std::fs::create_dir_all(&worlds).unwrap();
        let dir=worlds.join(QA_CITY_SLUG);
        let path=dir.join(crate::shell::WORLD_SAVE_FILE);
        let ordinary=worlds.join("mundo-legado.dvxl");
        std::fs::write(&ordinary,&old_bytes).unwrap();
        let empty=World::new_dimension(seed,Dimension::Final);
        let inner=save::game_to_bytes_dimensions(seed,&empty,Some(&player),&extras,&[]);
        CityProfile::create_new(&dir,&inner,plan).unwrap();

        let mut app=App::build(AudioEngine::silent_for_test);
        assert!(app.load_save_in_preview_scope(&path,None).is_err());
        app.load_save_in_preview_scope(&path,Some(&root)).unwrap();
        assert!(app.world.has_ship_only_progression());
        assert_eq!(app.world.item_frames(),&[frame]);
        assert_eq!(app.world.ship_treasures().len(),2);
        app.world.ensure_chunk(legacy_at);
        assert_eq!(app.world.get_block(legacy),AIR);
        // Mesmo um baú que o jogador coloca no centro não recebe loot da bancada.
        app.world.set_block_quiet(legacy,crate::block::CHEST);
        assert_eq!(activate_outer_island_chests(app.world.seed,&app.world,&mut app.chests,
            &mut app.structures.delivered,&items,near),0);
        assert!(app.chests.is_empty());
        app.current_world=Some(WorldEntry {name:"QA Navio do End".into(),slug:QA_CITY_SLUG.into(),dir,
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        app.screen=ShellScreen::Playing;
        app.survival.mode=GameMode::Survival;
        app.grabbed=true;
        app.ui_open=false;
        app.mouse_left=true;
        app.break_tick(0.05);
        assert_eq!(app.world.item_frames()[0].state,FrameState::Empty);
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_ELYTRA).count(),1);
        assert!(app.save_game());
        app.load_save_in_preview_scope(&path,Some(&root)).unwrap();
        assert!(app.world.has_ship_only_progression());
        assert_eq!(app.world.item_frames()[0].state,FrameState::Empty);
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_ELYTRA).count(),1);

        app.load_save_in_preview_scope(&ordinary,Some(&root)).unwrap();
        assert!(!app.world.has_ship_only_progression());
        assert!(app.world.item_frames().is_empty());
        assert_eq!(app.world.get_block(legacy),crate::block::CHEST);
        assert!(app.chests[&legacy].slots.iter().flatten().any(|s|s.item==ITEM_ELYTRA));
        assert_eq!(std::fs::read(&ordinary).unwrap(),old_bytes);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn moldura_no_clique_real_soltar_sem_colidir_e_nao_duplicar_no_save() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new_dimension(1,Dimension::Final);
        let f=ItemFrame::from_ship_marker(IVec3::new(8,160,9),0);
        app.world.set_block_quiet(f.support(),PURPUR_BLOCK);
        for z in 9..14 {app.world.set_block_quiet(IVec3::new(8,158,z),PURPUR_BLOCK);}
        assert!(app.world.register_ship_frame(f));
        app.player=Player::new(Vec3::new(8.5,159.0,11.5));
        app.player.yaw=0.;
        let diff=f.center()-app.player.eye();
        app.player.pitch=diff.y.atan2((diff.x*diff.x+diff.z*diff.z).sqrt());
        app.survival.mode=GameMode::Survival;
        app.screen=ShellScreen::Playing;
        app.grabbed=true;
        app.ui_open=false;
        app.mouse_left=true;
        // Uma parede opaca antes da moldura bloqueia seu hit.
        let wall=IVec3::new(8,160,10);
        app.world.set_block_quiet(wall,PURPUR_BLOCK);
        let eye=app.player.eye();
        assert!(!app.attack_ship_frame(eye,app.player.look_dir()));
        app.world.set_block_quiet(wall,AIR);
        app.break_tick(0.05);
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack.item,ITEM_ELYTRA);
        assert_eq!(app.world.item_frames()[0].state,FrameState::Empty);
        app.break_tick(0.5);
        assert_eq!(app.drops.len(),1);
        app.world.set_drop_records(&app.drops,&app.items).unwrap();
        let save=crate::save::world_to_bytes(&app.world);
        app.world=crate::save::game_from_bytes(&save).unwrap().world;
        app.drops=app.world.take_drop_records();
        assert_eq!(app.world.item_frames()[0].state,FrameState::Empty);
        app.break_tick(0.5);
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack.item,ITEM_ELYTRA);
        assert!(!app.world.register_ship_frame(f));
    }
}

#[cfg(test)]
mod dot_shulker_app {
    use super::*;
    fn reward_arena(want_shell: bool) -> (App, IVec3) {
        use crate::vanilla_loot::{shulker_shell_fallback, LootContext};
        let mut app = App::build(AudioEngine::silent_for_test);
        app.swap_to_dimension(Dimension::Final);
        app.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0, 0)));
        let marker = IVec3::new(7, 160, 7);
        for x in 6..=12 {
            app.world.set_block(IVec3::new(x, 159, 7), crate::block::PURPUR_BLOCK);
        }
        assert!(app.endgame.shulkers.register(&app.world, marker));
        let guard = &app.endgame.shulkers.guards[0];
        let data = crate::vanilla_data::global();
        let shell_from = |seed| {
            let mut ctx = LootContext::new(guard.loot_seed(seed));
            ctx.killed_by_player = true;
            ctx.has_entity = true;
            data.and_then(|v| v.loot.shulker.as_ref().map(|table| {
                v.roll_loot(table, &ctx, &app.items).iter().any(|s| s.item == crate::item::ITEM_SHULKER_SHELL)
            })).unwrap_or_else(|| shulker_shell_fallback(&ctx))
        };
        app.world.seed = (0..256).find(|&s| shell_from(s) == want_shell).unwrap();
        app.screen = ShellScreen::Playing;
        app.player = Player::new(Vec3::new(9.5, 160., 7.5));
        app.fall_peak_y = 160.;
        app.survival.mode = GameMode::Survival;
        (app, marker)
    }

    #[test]
    fn shulker_golpe_final_paga_uma_vez_mesmo_apos_sair_salvar_e_reabrir() {
        use crate::item::{ITEM_DIAMOND_SWORD, ITEM_SHULKER_SHELL};
        let (mut app, marker) = reward_arena(true);
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_DIAMOND_SWORD, 1));
        let eye = app.player.eye();
        let center = app.endgame.shulkers.guards[0].center();
        let aim = (center - eye).normalized();
        for _ in 0..40 {
            if app.endgame.shulkers.guards[0].health <= 0. { break; }
            app.attack_cooldown = 0.;
            assert!(app.attack_shulker(eye, aim));
        }
        assert_eq!(app.endgame.shulkers.guards[0].health, 0.);
        let assert_reward = |a: &App| {
            assert_eq!(a.drops.len(), 1);
            assert_eq!((a.drops[0].stack.item, a.drops[0].stack.count), (ITEM_SHULKER_SHELL, 1));
            assert_eq!(a.orbs.iter().map(|o| o.amount).sum::<u32>(), 5);
        };
        assert_reward(&app);
        app.swap_to_dimension(Dimension::Overworld);
        let dir = std::env::temp_dir().join(format!("techcraft-shulker-reward-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let save_path = dir.join("mundo.dvxl");
        app.current_world = Some(crate::shell::WorldEntry {
            name: "QA shulker".into(), slug: "qa-shulker".into(), dir: dir.clone(),
            save_path: save_path.clone(), seed: None, mode: None, size_bytes: 0, modified_unix: None,
        });
        assert!(app.save_game());
        let mut reopened = App::build(AudioEngine::silent_for_test);
        let result = reopened.load_save_from(&save_path);
        std::fs::remove_dir_all(dir).unwrap();
        result.unwrap();
        assert!(reopened.endgame.shulkers.guards.is_empty());
        reopened.swap_to_dimension(Dimension::Final);
        assert_eq!(reopened.endgame.shulkers.guards.len(), 1);
        assert_eq!(reopened.endgame.shulkers.guards[0].health, 0.);
        assert!(reopened.world.is_resident(marker));
        assert!(!reopened.endgame.shulkers.register(&reopened.world, marker));
        assert!(!reopened.attack_shulker(eye, aim));
        assert_reward(&reopened);
    }

    #[test]
    fn shulker_flecha_rebate_fechado_e_paga_xp_sem_casco_quando_aberto() {
        let (mut app, _) = reward_arena(false);
        let center = app.endgame.shulkers.guards[0].center();
        // Fora do alcance de visão para confirmar a colisão fechada.
        app.player.pos.x = 29.5;
        let arrow = Projectile::new(ProjectileKind::PlayerArrow,
            center + Vec3::new(1., 0., 0.), Vec3::new(-40., 0., 0.), 100.);
        app.endgame.projectiles.push(arrow);
        app.update(0.05);
        assert_eq!(app.endgame.shulkers.guards[0].health, 30.);
        assert!(app.drops.is_empty() && app.orbs.is_empty());
        assert!(app.endgame.projectiles.iter().any(|p| p.kind == ProjectileKind::PlayerArrow && p.vel.x > 0.));
        app.endgame.projectiles.clear();
        app.player.pos = Vec3::new(10.5, 160., 7.5);
        app.update(0.05);
        assert!(!app.endgame.shulkers.guards[0].is_closed());
        app.endgame.projectiles.push(arrow);
        app.update(0.05);
        assert_eq!(app.endgame.shulkers.guards[0].health, 0.);
        assert_eq!(app.orbs.iter().map(|o| o.amount).sum::<u32>(), 5);
        assert!(app.drops.is_empty());
        app.apply_shulker_player_hit(0, 100., true);
        assert_eq!(app.orbs.iter().map(|o| o.amount).sum::<u32>(), 5);
        assert!(app.drops.is_empty());
    }

    #[test]
    fn sentinela_acerta_quatro_e_aplica_levitacao_por_dez_segundos() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new_dimension(17,Dimension::Final);
        app.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
        for z in 6..=8 { for x in 6..=13 {
            app.world.set_block_quiet(IVec3::new(x,159,z),crate::block::PURPUR_BLOCK);
        }}
        app.player=Player::new(Vec3::new(11.5,160.,7.5));
        app.fall_peak_y=160.;
        app.survival=SurvivalState::new();
        app.survival.hunger=10.; // isola a regeneração natural após o acerto
        app.survival.saturation=0.;
        app.settings.difficulty=crate::shell::Difficulty::Normal;
        app.screen=ShellScreen::Playing;
        assert!(app.endgame.shulkers.register(&app.world,IVec3::new(7,160,7)));
        let before=app.survival.health;
        for _ in 0..44 {
            app.update(0.05);
            if app.survival.effects.amplifier(EffectKind::Levitation).is_some() {break;}
        }
        assert_eq!(app.survival.health,before-4.);
        assert_eq!(app.survival.effects.amplifier(EffectKind::Levitation),Some(0));
        let remaining=app.survival.effects.iter().find(|e|e.kind==EffectKind::Levitation).unwrap().remaining;
        assert!((9.9..=10.0).contains(&remaining));
        // Trava o fixture no primeiro impacto e testa a subida real.
        app.endgame.shulkers=crate::shulker::Sentries::default();
        let feet=app.player.pos.y;
        for _ in 0..20 {app.update(0.05);}
        assert!(app.player.pos.y>feet+0.7);
        assert_eq!(app.survival.health,before-4.);
    }
}

#[cfg(test)]
mod dot_tesouro_navio_app {
    use super::*;
    #[test]
    fn tampa_bloqueada_nao_consume_loot_abertura_real_conserva_estado() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new_dimension(22,Dimension::Final);
        let chest=IVec3::new(1,184,1);
        let above=chest+IVec3::new(0,1,0);
        app.world.set_block_quiet(chest,crate::block::CHEST);
        assert!(app.world.register_ship_treasure(above));
        app.world.set_block_quiet(above,crate::block::STONE);
        app.open_chest_with_loot(chest,|_,_|panic!("não sorteia com a tampa bloqueada"));
        assert!(app.chest_open.is_none());
        assert!(!app.world.ship_treasures()[0].resolved);
        app.world.set_block_quiet(above,crate::block::AIR);
        app.open_chest_with_loot(chest,|_,reg|Some(vec![ItemStack::new(reg,crate::item::ITEM_DIAMOND,2)]));
        assert_eq!(app.chest_open,Some(chest));
        assert_eq!(app.chests.get_mut(&chest).unwrap().take_contents()[0].count,2);
        app.close_ui();
        app.open_chest_with_loot(chest,|_,_|panic!("não sorteia de novo"));
        assert!(app.chests[&chest].is_empty());
    }
}

#[cfg(test)]
mod tests_hotbar_scroll {
    use super::*;

    fn playing() -> App {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.screen = ShellScreen::Playing;
        app.set_grab(true);
        app
    }

    #[test]
    fn rodinha_troca_item_real_e_roda_nos_dois_sentidos() {
        let mut app = playing();
        for (slot, item) in [(0, crate::item::ITEM_STONE), (8, crate::item::ITEM_RAW_IRON)] {
            app.survival.inventory.slots[slot] = Some(ItemStack::new(&app.items, item, 1));
        }
        app.select_hotbar(0);
        app.scroll_wheel(MouseScrollDelta::LineDelta(0.0, 1.0));
        assert_eq!(app.survival.inventory.selected, 8);
        assert_eq!(app.held_stack().unwrap().item, crate::item::ITEM_RAW_IRON);
        app.scroll_wheel(MouseScrollDelta::LineDelta(0.0, -1.0));
        assert_eq!(app.survival.inventory.selected, 0);
        assert_eq!(app.held_stack().unwrap().item, crate::item::ITEM_STONE);
        app.scroll_wheel(MouseScrollDelta::LineDelta(0.0, -3.0));
        assert_eq!(app.survival.inventory.selected, 3);
    }

    #[test]
    fn rodinha_acumula_movimentos_fracionarios_e_ignora_horizontal() {
        let mut app = playing();
        app.select_hotbar(0);
        let pixels = |x, y| MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(x, y));
        for _ in 0..3 {
            app.scroll_wheel(pixels(0.0, -10.0));
        }
        app.scroll_wheel(pixels(-40.0, 0.0));
        assert_eq!(app.survival.inventory.selected, 0);
        app.scroll_wheel(pixels(0.0, -10.0));
        assert_eq!(app.survival.inventory.selected, 1);
        app.scroll_wheel(pixels(0.0, 30.0));
        app.scroll_wheel(pixels(0.0, -40.0));
        assert_eq!(app.survival.inventory.selected, 2);
    }

    #[test]
    fn rodinha_do_criativo_nao_navega_catalogo_dentro_da_caixa_ou_do_funil() {
        use crate::hud::CreativeTab;
        let mut app = playing();
        app.survival.mode = GameMode::Creative;
        app.open_ui(2, 2);
        app.switch_creative_tab(CreativeTab::Search, false);
        app.select_hotbar(2);
        let down = MouseScrollDelta::LineDelta(0.0, -1.0);
        assert!(app.creative_inventory_open());
        app.scroll_wheel(down);
        assert_eq!(app.creative_page, 1);

        let pos = IVec3::new(4, 80, 4);
        app.shulker_box_open = Some(pos);
        assert!(!app.creative_inventory_open(), "a caixa deve ficar dona do teclado");
        app.scroll_wheel(down);
        assert_eq!(app.creative_page, 1);
        assert_eq!(app.survival.inventory.selected, 2);

        app.shulker_box_open = None;
        app.hopper_qa_open = Some(pos);
        assert!(!app.creative_inventory_open(), "o funil deve ficar dono do teclado");
        app.scroll_wheel(down);
        assert_eq!(app.creative_page, 1);
        assert_eq!(app.survival.inventory.selected, 2);

        app.hopper_qa_open = None;
        assert!(app.creative_inventory_open());
        app.scroll_wheel(MouseScrollDelta::LineDelta(0.0, 1.0));
        assert_eq!(app.creative_page, 0);
        println!("CREATIVE_CONTAINER_FOCUS_OK box=1 hopper=1 hotbar_preserved=1 navigation_restored=1");
    }

    #[test]
    fn rodinha_nao_troca_item_em_menu_inventario_ou_sem_foco() {
        let mut app = playing();
        app.select_hotbar(0);
        let down = MouseScrollDelta::LineDelta(0.0, -1.0);
        app.screen = ShellScreen::Paused;
        app.scroll_wheel(down);
        assert_eq!(app.survival.inventory.selected, 0);
        app.screen = ShellScreen::Playing;
        app.ui_open = true;
        app.scroll_wheel(down);
        assert_eq!(app.survival.inventory.selected, 0);
        app.ui_open = false;
        app.set_grab(false);
        app.scroll_wheel(down);
        assert_eq!(app.survival.inventory.selected, 0);
        app.set_grab(true);
        app.scroll_wheel(down);
        assert_eq!(app.survival.inventory.selected, 1);
    }
}


#[cfg(test)]
mod tests_inventario_java {
    use super::*;

    #[test]
    fn clique_java_move_pilhas_e_respeita_o_tipo_da_armadura() {
        let mut app = App::build(AudioEngine::silent_for_test);
        let layout = crate::hud::java_inventory_layout(1280, 720);
        let [head, chest, _, _, shield] = layout.equipment.unwrap();
        let stone = ItemStack::new(&app.items, crate::item::ITEM_STONE, 4);
        let helmet = ItemStack::new(&app.items, crate::item::ITEM_IRON_HELMET, 1);
        let click = |app: &mut App, r: (f32, f32, f32, f32), right: bool| {
            app.mouse_ndc = ((r.0 + r.2) / 2., (r.1 + r.3) / 2.);
            app.personal_inventory_click(&layout, right);
        };
        app.survival.inventory.slots[9] = Some(helmet);
        app.survival.inventory.slots[0] = Some(stone);
        click(&mut app, layout.inventory[9], false);
        click(&mut app, chest, false);
        assert_eq!(app.cursor_stack, Some(helmet));
        assert_eq!(app.survival.armor[1], None);
        click(&mut app, head, false);
        assert_eq!(app.survival.armor[0], Some(helmet));
        assert_eq!(app.cursor_stack, None);
        click(&mut app, head, true);
        assert_eq!(app.cursor_stack, Some(helmet));
        click(&mut app, layout.inventory[9], false);
        click(&mut app, layout.inventory[0], false);
        click(&mut app, shield, true);
        assert_eq!(app.survival.offhand().unwrap().count, 1);
        assert_eq!(app.cursor_stack.unwrap().count, 3);
        click(&mut app, layout.craft[0], true);
        assert_eq!(app.craft_grid.cells[0].unwrap().count, 1);
        assert_eq!(app.cursor_stack.unwrap().count, 2);
    }
}

#[cfg(test)]
mod tests_criativo_pessoal {
    use super::*;
    fn center(r:(f32,f32,f32,f32))->(f32,f32) { ((r.0+r.2)*0.5,(r.1+r.3)*0.5) }

    #[test]
    fn criativo_reusa_resultados_entre_quadros_e_refaz_ao_mudar_a_busca() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.switch_creative_tab(crate::hud::CreativeTab::Search, false);
        let all=app.creative_filtered();
        assert!(!all.is_empty());
        assert!(Arc::ptr_eq(&all,&app.creative_filtered()));
        app.creative_search="Afiação IV".into();
        let filtered=app.creative_filtered();
        assert_eq!(&*filtered,&[CreativeOffer::Book(crate::enchant::Enchantment::Sharpness,4)]);
        assert!(!Arc::ptr_eq(&all,&filtered));
        assert!(Arc::ptr_eq(&filtered,&app.creative_filtered()));
        app.creative_search.clear();
        assert_eq!(&*all,&*app.creative_filtered());
    }

    #[test]
    fn criativo_clica_abas_troca_filtro_e_preserva_cursor() {
        use crate::hud::CreativeTab::{Building, Combat, Food, Search};
        use crate::item::{ITEM_COBBLESTONE, ITEM_BREAD, ITEM_IRON_SWORD};
        let mut app=App::build(AudioEngine::silent_for_test);
        app.screen=ShellScreen::Playing;
        app.survival.mode=GameMode::Creative;
        app.open_ui(2,2);
        let layout=creative_layout(app.aspect());
        assert_eq!(app.creative_tab, Building);
        let held=ItemStack::new(&app.items,ITEM_COBBLESTONE,12);
        app.cursor_stack=Some(held);
        for (tab,expected) in [(Food,ITEM_BREAD), (Combat,ITEM_IRON_SWORD)] {
            app.creative_page=4;
            app.mouse_ndc=center(tab.rect(layout.panel));
            app.ui_click(false);
            assert_eq!(app.creative_tab,tab);
            assert_eq!(app.creative_page,0);
            assert_eq!(app.cursor_stack,Some(held));
            assert!(app.creative_filtered().contains(&CreativeOffer::Item(expected)));
            assert!(!app.creative_filtered().contains(&CreativeOffer::Item(ITEM_COBBLESTONE)));
        }
        app.mouse_ndc=center(Search.rect(layout.panel));
        app.ui_click(false);
        assert!(app.creative_search_focused);
        assert!(app.creative_filtered().contains(&CreativeOffer::Item(ITEM_COBBLESTONE)));
        assert_eq!(app.cursor_stack,Some(held));
    }

    #[test]
    fn aba_pessoal_criativa_equipa_e_volta_sem_mudar_modo_nem_pilha() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.screen=ShellScreen::Playing;
        app.survival.mode=GameMode::Creative;
        app.open_ui(2,2);
        let catalog=creative_layout(app.aspect());
        app.mouse_ndc=center(crate::hud::creative_personal_tab(&catalog));
        app.ui_click(false);
        assert!(app.creative_personal);
        let personal=app.creative_personal_layout();
        let equipment=personal.items.equipment.unwrap();
        let helmet=ItemStack::new(&app.items,crate::item::ITEM_IRON_HELMET,1);
        app.cursor_stack=Some(helmet);
        app.mouse_ndc=center(equipment[1]);
        app.ui_click(false);
        assert_eq!(app.cursor_stack,Some(helmet));
        app.mouse_ndc=center(equipment[0]);
        app.ui_click(false);
        assert_eq!(app.survival.armor[0],Some(helmet));
        assert!(app.cursor_stack.is_none());

        let plank=ItemStack::new(&app.items,crate::item::ITEM_PLANKS,5);
        app.cursor_stack=Some(plank);
        app.mouse_ndc=center(equipment[4]);
        app.ui_click(false);
        assert_eq!(app.survival.offhand(),Some(plank));
        app.ui_click(false);
        assert_eq!(app.cursor_stack,Some(plank));

        let page_before=app.creative_page;
        app.scroll_wheel(MouseScrollDelta::LineDelta(0.,-2.));
        assert_eq!(app.creative_page,page_before);
        app.mouse_ndc=center(crate::hud::CreativeTab::Building.rect(personal.items.panel));
        app.ui_click(false);
        assert!(!app.creative_personal);
        assert_eq!(app.cursor_stack,Some(plank));
        assert_eq!(app.survival.armor[0],Some(helmet));
        assert!(app.survival.mode.is_creative());
        assert!(app.craft_grid.cells.iter().all(Option::is_none));
    }
}

#[cfg(test)]
mod tests_livro_inventario {
    use super::*;
    use crate::hud::java_inventory_layout;
    use crate::item::{ITEM_CRAFTING_TABLE, ITEM_PLANKS};

    fn center(rect: (f32,f32,f32,f32)) -> (f32,f32) {
        ((rect.0+rect.2)*0.5,(rect.1+rect.3)*0.5)
    }

    #[test]
    fn livro_pessoal_clica_na_bancada_e_usa_a_saida_real() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.screen=ShellScreen::Playing;
        app.survival.mode=crate::survival::GameMode::Survival;
        app.open_ui(2,2);
        app.survival.inventory=Inventory::new();
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_PLANKS,4));
        let base=java_inventory_layout(1280,720);
        let (_,book)=app.recipe_book_geometry(&base).unwrap();
        app.mouse_ndc=center(book.toggle);
        app.personal_inventory_screen_click(&base,false);
        assert!(app.recipe_book.open);
        let (layout,book)=app.recipe_book_geometry(&base).unwrap();
        app.refresh_recipe_book();
        let i=app.recipe_book.available.iter().position(|&i|app.recipes[i].output==ITEM_CRAFTING_TABLE).unwrap();
        app.mouse_ndc=center(book.recipes[i]);
        app.personal_inventory_screen_click(&base,false);
        assert_eq!(app.survival.inventory.count_item(ITEM_PLANKS),0);
        assert!(app.cursor_stack.is_none());
        assert_eq!(app.craft_grid.preview(&app.recipes,&app.items).unwrap().item,ITEM_CRAFTING_TABLE);
        app.mouse_ndc=center(layout.output);
        app.personal_inventory_screen_click(&base,false);
        assert_eq!(app.cursor_stack.unwrap().item,ITEM_CRAFTING_TABLE);
        assert!(app.craft_grid.cells.iter().all(Option::is_none));
        app.close_ui();
        assert!(!app.recipe_book.open);
        assert_eq!(app.survival.inventory.count_item(ITEM_CRAFTING_TABLE),1);
    }
    #[test]
    fn shift_no_livro_da_bancada_prepara_e_fabrica_duas_picaretas() {
        use crate::item::{ITEM_IRON_INGOT,ITEM_IRON_PICKAXE,ITEM_STICK};
        let mut app=App::build(AudioEngine::silent_for_test);
        app.screen=ShellScreen::Playing;
        app.survival.mode=crate::survival::GameMode::Survival;
        app.open_ui(3,3);
        app.survival.inventory=Inventory::new();
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_IRON_INGOT,6));
        app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_STICK,4));
        let base=crate::hud::java_crafting_layout(1280,720);
        let (_,book)=app.recipe_book_geometry(&base).unwrap();
        assert!(base.equipment.is_none());
        app.mouse_ndc=center(book.toggle);
        app.personal_inventory_screen_click(&base,false);
        app.refresh_recipe_book();
        let (layout,book)=app.recipe_book_geometry(&base).unwrap();
        let index=app.recipe_book.available.iter().position(|&i|app.recipes[i].output==ITEM_IRON_PICKAXE).unwrap();
        app.keys.insert(KeyCode::ShiftLeft);
        app.mouse_ndc=center(book.recipes[index]);
        app.personal_inventory_screen_click(&base,false);
        assert_eq!(app.craft_grid.cells.iter().flatten().count(),5);
        assert!(app.craft_grid.cells.iter().flatten().all(|s|s.count==2));
        app.mouse_ndc=center(layout.output);
        app.personal_inventory_screen_click(&base,false);
        assert_eq!(app.survival.inventory.count_item(ITEM_IRON_PICKAXE),2);
        assert!(app.cursor_stack.is_none() && app.craft_grid.cells.iter().all(Option::is_none));
    }

    #[test]
    fn descoberta_do_livro_fica_visivel_sem_ingredientes_depois_de_restaurar() {
        use crate::item::{ITEM_LOG,ITEM_STICK};
        use crate::vanilla_data::recipe_discovery::DiscoverySession;
        let dir=std::env::temp_dir().join(format!("techcraft-livro-app-descoberta-{}",std::process::id()));
        let r=dir.join("data/minecraft/recipe/graveto_livro_teste.json");
        let a=dir.join("data/minecraft/advancement/recipes/exemplo/graveto_livro_teste.json");
        for p in [&r,&a] { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); }
        std::fs::write(r,br#"{"type":"minecraft:crafting_shaped","pattern":["A","A"],"key":{"A":"minecraft:oak_planks"},
            "result":{"id":"minecraft:stick","count":4}}"#).unwrap();
        std::fs::write(a,br#"{"criteria":{"viu_tora":{"trigger":"minecraft:inventory_changed",
            "conditions":{"items":[{"items":"minecraft:oak_log"}]}}},"requirements":[["viu_tora"]],
            "rewards":{"recipes":["minecraft:graveto_livro_teste"]}}"#).unwrap();
        let data=crate::vanilla_data::load_from_path(&dir).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        app.screen=ShellScreen::Playing;
        app.survival.mode=crate::survival::GameMode::Survival;
        app.open_ui(2,2);
        app.recipes=data.recipes.clone();
        app.recipe_discovery=DiscoverySession::new(Some(&data),&app.recipes,Default::default());
        app.survival.inventory=Inventory::new();
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_PLANKS,2));
        app.refresh_recipe_book();
        assert!(app.recipe_book.available.is_empty());

        app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_LOG,1));
        app.refresh_recipe_book();
        assert_eq!(app.recipe_book.available,vec![0]);
        assert!(app.recipe_book.craftable.contains(&0));
        let base=java_inventory_layout(1280,720);
        let (_,book)=app.recipe_book_geometry(&base).unwrap();
        app.mouse_ndc=center(book.toggle);
        app.personal_inventory_screen_click(&base,false);
        let (layout,book)=app.recipe_book_geometry(&base).unwrap();
        app.mouse_ndc=center(book.recipes[0]);
        app.personal_inventory_screen_click(&base,false);
        app.mouse_ndc=center(layout.output);
        app.personal_inventory_screen_click(&base,false);
        assert_eq!((app.cursor_stack.unwrap().item,app.cursor_stack.unwrap().count),(ITEM_STICK,4));
        app.close_ui();
        app.survival.inventory.slots[1]=None;
        assert_eq!(app.survival.inventory.count_item(ITEM_PLANKS),0);
        assert_eq!(app.survival.inventory.count_item(ITEM_LOG),0);

        let bytes=app.recipe_discovery.archived().encode().unwrap();
        let saved=crate::vanilla_data::recipe_discovery::DiscoverySave::decode(&bytes).unwrap();
        app.recipe_discovery=DiscoverySession::new(Some(&data),&app.recipes,saved);
        app.open_ui(2,2);
        app.refresh_recipe_book();
        assert!(app.recipe_book.available.is_empty());
        let (_,book)=app.recipe_book_geometry(&base).unwrap();
        app.mouse_ndc=center(book.toggle);
        app.personal_inventory_screen_click(&base,false);
        let (_,book)=app.recipe_book_geometry(&base).unwrap();
        app.mouse_ndc=center(book.filter);
        app.personal_inventory_screen_click(&base,false);
        app.refresh_recipe_book();
        assert_eq!(app.recipe_book.available,vec![0]);
        assert!(!app.recipe_book.craftable.contains(&0));
        app.mouse_ndc=center(book.recipes[0]);
        app.personal_inventory_screen_click(&base,false);
        assert!(app.craft_grid.cells.iter().all(Option::is_none));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn buscar_no_livro_captura_e_sem_fechar_inventario() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.screen=ShellScreen::Playing;
        app.survival.mode=crate::survival::GameMode::Survival;
        app.open_ui(2,2);
        let base=java_inventory_layout(1280,720);
        let (_,book)=app.recipe_book_geometry(&base).unwrap();
        app.mouse_ndc=center(book.toggle);
        app.personal_inventory_screen_click(&base,false);
        let (_,book)=app.recipe_book_geometry(&base).unwrap();
        app.mouse_ndc=center(book.search);
        app.personal_inventory_screen_click(&base,false);
        assert!(app.recipe_book_key(KeyCode::KeyE,Some("é")));
        assert!(app.ui_open && app.recipe_book.open);
        assert_eq!(app.recipe_book.search,"é");
        assert!(app.recipe_book_key(KeyCode::Backspace,None));
        assert!(app.recipe_book.search.is_empty());
        assert!(app.recipe_book_key(KeyCode::Enter,None));
        assert!(!app.recipe_book_key(KeyCode::KeyE,Some("e")));
    }

    #[test]
    fn linha_de_pesca_curva_sem_soltar_as_alcas_e_tem_orcamento_fixo() {
        let start=Vec3::new(0.,64.,0.);
        let end=Vec3::new(9.,63.,1.);
        let d=(end-start).length();
        assert_eq!(fishing_line_point(start,end,d,0.),start);
        assert_eq!(fishing_line_point(start,end,d,1.),end);
        let mid=fishing_line_point(start,end,d,0.5);
        assert!(mid.y<(start.y+end.y)*0.5);
        let mut v=Vec::new();
        push_fishing_line(&mut v,start,end,(end-start).normalized(),[1.,1.]);
        assert_eq!(v.len(),FISHING_LINE_SEGMENTS*12);
        assert!(v.iter().flat_map(|v|v.position).all(f32::is_finite));
        assert_ne!(v[0].position,v[1].position);
    }

    #[test]
    fn botao_do_meio_pega_o_bloco_mirado_mas_so_cria_no_criativo() {
        use crate::item::{ITEM_CHEST,ITEM_STONE};
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(42);
        app.screen=ShellScreen::Playing;
        app.player=Player::new(Vec3::new(8.5,160.,11.5));
        let pos=IVec3::new(8,161,8);
        let chest=crate::storage::chest_block(crate::storage::ChestPose {
            facing:crate::storage::ChestFacing::East,half:crate::storage::ChestHalf::Single,
        });
        app.world.set_block_quiet(pos,chest);
        app.survival.inventory=Inventory::new();
        app.survival.mode=GameMode::Survival;
        assert!(!app.pick_look_block());
        assert_eq!(app.survival.inventory.count_item(ITEM_CHEST),0);
        app.survival.inventory.slots[12]=Some(ItemStack::new(&app.items,ITEM_CHEST,7));
        assert!(app.pick_look_block());
        assert_eq!(app.survival.inventory.held().unwrap().count,7);
        assert_eq!(app.survival.inventory.count_item(ITEM_CHEST),7);
        app.world.set_block_quiet(pos,crate::block::STONE);
        app.survival.mode=GameMode::Creative;
        assert!(app.pick_look_block());
        assert!(app.pick_look_block());
        assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_STONE);
        assert_eq!(app.survival.inventory.count_item(ITEM_STONE),1);
    }

    #[test]
    fn encantamento_java_usa_opcao_clicada_e_gasta_um_lapis() {
        use crate::item::{ITEM_IRON_SWORD, ITEM_LAPIS, ITEM_STONE};
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(42);
        app.screen=ShellScreen::Playing;
        app.survival.mode=crate::survival::GameMode::Survival;
        let pos=IVec3::new(0,120,0);
        app.open_enchant(pos);
        let l=crate::hud::java_enchant_layout(1280,720);
        let stack=|app:&App,id,count| ItemStack::new(&app.items,id,count);
        app.mouse_ndc=center(l.lapis);
        app.cursor_stack=Some(stack(&app,ITEM_STONE,2));
        app.enchant_click_at(pos,&l,false);
        assert_eq!(app.cursor_stack.unwrap().item,ITEM_STONE);
        app.cursor_stack=Some(stack(&app,ITEM_LAPIS,3));
        app.enchant_click_at(pos,&l,false);
        assert_eq!(app.enchanting[&pos].lapis.unwrap().count,3);
        app.mouse_ndc=center(l.item);
        app.cursor_stack=Some(stack(&app,ITEM_IRON_SWORD,1));
        app.enchant_click_at(pos,&l,false);
        assert!(app.cursor_stack.is_none());
        app.mouse_ndc=center(l.options[0]);
        app.enchant_click_at(pos,&l,false);
        assert!(app.enchanting[&pos].item.unwrap().enchants.is_empty());
        assert_eq!(app.enchanting[&pos].lapis.unwrap().count,3);
        app.survival.experience.add(128);
        let before=app.survival.experience.level;
        app.enchant_click_at(pos,&l,false);
        assert!(!app.enchanting[&pos].item.unwrap().enchants.is_empty());
        assert_eq!(app.enchanting[&pos].lapis.unwrap().count,2);
        assert_eq!(app.survival.experience.level,before-1);
    }

    #[test]
    fn bigorna_pt_br_digita_apaga_e_aplica_por_clique_real() {
        use crate::item::ITEM_IRON_SWORD;
        let mut app=App::build(AudioEngine::silent_for_test);
        app.screen=ShellScreen::Playing;
        app.survival.mode=crate::survival::GameMode::Survival;
        app.survival.experience.add(7);
        app.survival.use_counter=1;
        let pos=IVec3::new(0,120,0);
        app.world.set_block_quiet(pos,crate::block::ANVIL);
        let layout=crate::hud::java_anvil_layout(1280,720);
        app.open_anvil(pos);
        app.cursor_stack=Some(ItemStack::new(&app.items,ITEM_IRON_SWORD,1));
        app.mouse_ndc=center(layout.left);
        app.anvil_click_at(pos,&layout,false);
        assert!(app.anvil_key(KeyCode::KeyG,Some("Guardião Á")));
        assert!(app.anvil_key(KeyCode::Backspace,None));
        assert_eq!(app.anvils[&pos].rename,"Guardião ");
        assert!(app.anvil_key(KeyCode::KeyD,Some("do Açude")));
        assert_eq!(app.anvils[&pos].rename,"Guardião do Açude");
        for glyph in ['ã','ç','Á','é'] { assert!(crate::hud::glyph_has_ink(glyph)); }
        app.mouse_ndc=center(layout.output);
        app.anvil_click_at(pos,&layout,false);
        assert_eq!(app.cursor_stack.unwrap().name.unwrap().as_str(),"Guardião do Açude");
        assert_eq!(app.survival.experience.level,0);
        assert!(app.anvils[&pos].left.is_none());
        println!("ANVIL_PT_BR_APP_OK chars=17 bytes=19 backspace=1 xp=1");
    }

    #[test]
    fn bigorna_java_clique_e_nome_nao_fecham_com_a_letra_e() {
        use crate::item::ITEM_IRON_SWORD;
        let mut app=App::build(AudioEngine::silent_for_test);
        app.screen=ShellScreen::Playing;
        app.survival.mode=crate::survival::GameMode::Survival;
        app.survival.experience.add(7);
        let pos=IVec3::new(0,120,0);
        app.world.set_block_quiet(pos,crate::block::ANVIL);
        app.survival.use_counter=1; // sem desgaste nessa tentativa
        let layout=crate::hud::java_anvil_layout(1280,720);
        app.open_anvil(pos);
        assert!(!app.anvil_key(KeyCode::KeyE,Some("e")));
        app.cursor_stack=Some(ItemStack::new(&app.items,ITEM_IRON_SWORD,1));
        app.mouse_ndc=center(layout.left);
        app.anvil_click_at(pos,&layout,false);
        assert!(app.cursor_stack.is_none());
        assert!(app.anvil_key(KeyCode::KeyE,Some("E")));
        assert!(app.anvil_key(KeyCode::KeyL,Some("lo")));
        assert!(app.anvil_key(KeyCode::Backspace,None));
        assert!(app.anvil_key(KeyCode::KeyO,Some("o")));
        assert!(!app.anvil_key(KeyCode::Escape,None));
        assert!(app.ui_open);
        app.mouse_ndc=center(layout.output);
        app.anvil_click_at(pos,&layout,false);
        let stack=app.cursor_stack.unwrap();
        assert_eq!(stack.name.unwrap().as_str(),"Elo");
        assert_eq!(app.survival.experience.level,0);
        assert!(app.anvils[&pos].left.is_none());
        assert!(app.anvils[&pos].rename.is_empty());
    }

    #[test]
    fn fornalha_java_rota_de_clique_respeita_entrada_combustivel_e_saida() {
        use crate::item::{ITEM_RAW_IRON,ITEM_IRON_INGOT,ITEM_COAL};
        let mut app=App::build(AudioEngine::silent_for_test);
        app.screen=ShellScreen::Playing;
        let kind=FurnaceKind::Furnace;
        let pos=IVec3::new(0,120,0);
        app.world.set_block_quiet(pos,crate::block::FURNACE);
        let layout=crate::hud::java_furnace_layout(1280,720);
        app.cursor_stack=Some(ItemStack::new(&app.items,ITEM_RAW_IRON,2));
        app.mouse_ndc=center(layout.fuel);
        app.furnace_click_at(pos,kind,&layout,false);
        assert_eq!(app.cursor_stack.unwrap().count,2);
        app.mouse_ndc=center(layout.input);
        app.furnace_click_at(pos,kind,&layout,false);
        assert!(app.cursor_stack.is_none());
        assert_eq!(app.furnaces[&pos].input.unwrap().item,ITEM_RAW_IRON);
        app.cursor_stack=Some(ItemStack::new(&app.items,ITEM_COAL,1));
        app.mouse_ndc=center(layout.fuel);
        app.furnace_click_at(pos,kind,&layout,false);
        assert_eq!(app.furnaces[&pos].fuel.unwrap().item,ITEM_COAL);
        app.furnaces.get_mut(&pos).unwrap().output=Some(ItemStack::new(&app.items,ITEM_IRON_INGOT,1));
        app.mouse_ndc=center(layout.output);
        app.furnace_click_at(pos,kind,&layout,false);
        assert_eq!(app.cursor_stack.unwrap().item,ITEM_IRON_INGOT);
        assert!(app.furnaces[&pos].output.is_none());
    }

    #[test]
    fn fornalha_q_e_ctrl_q_liberam_xp_so_na_primeira_retirada_da_saida() {
        use crate::block::{comparator_block, comparator_state, FURNACE, SMOKER, STONE};
        use crate::item::{ITEM_COAL, ITEM_COOKED_SALMON, ITEM_DIAMOND, ITEM_IRON_INGOT,
            ITEM_RAW_IRON, ITEM_SALMON};
        use std::{fs, time::{SystemTime, UNIX_EPOCH}};

        struct Temp(std::path::PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
        }
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = Temp(std::env::temp_dir().join(format!("tc-furnace-q-{}-{stamp}", std::process::id())));
        for (name, block, raw, product) in [
            ("fornalha", FURNACE, ITEM_RAW_IRON, ITEM_IRON_INGOT),
            ("defumador", SMOKER, ITEM_SALMON, ITEM_COOKED_SALMON),
        ] {
            let dir = root.0.join(name);
            fs::create_dir_all(&dir).unwrap();
            let path = dir.join(crate::shell::WORLD_SAVE_FILE);
            let mut app = App::build(AudioEngine::silent_for_test);
            app.world = World::new(42);
            app.screen = ShellScreen::Playing;
            app.survival = SurvivalState::new();
            app.player = Player::new(Vec3::new(7.5, 80., 11.5));
            app.player.pitch = -0.15;
            app.current_world = Some(WorldEntry {
                name: name.into(), slug: name.into(), dir, save_path: path.clone(),
                seed: None, mode: None, size_bytes: 0, modified_unix: None,
            });
            let pos = IVec3::new(7, 81, 8);
            let cmp = IVec3::new(8, 81, 8);
            app.world.set_block_quiet(pos, block);
            app.world.set_block_quiet(cmp, comparator_block(2, false, 0));
            for support in [pos, cmp] {
                app.world.set_block_quiet(support + IVec3::new(0, -1, 0), STONE);
            }

            let raw = ItemStack::new(&app.items, raw, 2);
            let fuel = ItemStack::new(&app.items, ITEM_COAL, 5);
            let output = ItemStack::new(&app.items, product, 4);
            let bag = ItemStack::new(&app.items, ITEM_DIAMOND, 3);
            app.furnaces.insert(pos, FurnaceState {
                input: Some(raw), fuel: Some(fuel), output: Some(output),
                xp_pending: 3.0, ..FurnaceState::new()
            });
            app.survival.inventory.slots[0] = Some(bag);
            app.use_right(true);
            assert_eq!(app.furnace_open, Some(pos));
            let layout = app.furnace_layout_for(FurnaceKind::from_block(block).unwrap()).0;
            let signal = |app: &mut App| {
                for _ in 0..6 {
                    app.redstone.tick_for_containers(
                        &mut app.world, 0.05, &app.furnaces, &app.chests, &app.items,
                    );
                }
                comparator_state(app.world.get_block(cmp)).unwrap().output
            };
            assert_eq!(signal(&mut app), 1);
            app.mouse_ndc = center(layout.output);
            app.cursor_stack = Some(bag);
            app.drop_key();
            assert!(app.drops.is_empty());
            assert!(app.orbs.is_empty());
            app.cursor_stack = None;

            app.mouse_ndc = center(layout.input);
            app.keys.insert(KeyCode::ControlRight);
            app.drop_key();
            app.mouse_ndc = center(layout.fuel);
            app.drop_key();
            app.keys.remove(&KeyCode::ControlRight);
            assert_eq!(app.furnaces[&pos].input, None);
            assert_eq!(app.furnaces[&pos].fuel, None);
            assert_eq!(app.furnaces[&pos].xp_pending, 3.0);
            assert!(app.orbs.is_empty());

            app.mouse_ndc = center(layout.output);
            app.drop_key();
            assert_eq!(app.furnaces[&pos].output, Some(ItemStack { count: 3, ..output }));
            assert_eq!(app.furnaces[&pos].xp_pending, 0.0);
            let xp = |app: &App| app.orbs.iter().map(|orb| orb.amount).sum::<u32>();
            assert_eq!(xp(&app), 3);
            assert_eq!(signal(&mut app), 1);
            app.keys.insert(KeyCode::ControlRight);
            app.drop_key();
            app.drop_key(); // saída vazia não pode repetir XP ou descartar a hotbar.
            app.keys.remove(&KeyCode::ControlRight);
            assert_eq!(app.furnaces[&pos].inventory_slots(), [None; 3]);
            assert_eq!(app.survival.inventory.slots[0], Some(bag));
            assert_eq!(xp(&app), 3);
            assert_eq!(signal(&mut app), 0);
            app.mouse_ndc = center(layout.inventory[0]);
            app.drop_key();

            let expected = [raw, fuel, ItemStack { count: 1, ..output },
                ItemStack { count: 3, ..output }, ItemStack { count: 1, ..bag }];
            let stacks = |app: &App| app.drops.iter().map(|d| d.stack).collect::<Vec<_>>();
            assert_eq!(stacks(&app), expected);
            assert!(app.save_game());
            app.load_save_from(&path).unwrap();
            assert_eq!(app.furnaces[&pos].inventory_slots(), [None; 3]);
            assert_eq!(app.furnaces[&pos].xp_pending, 0.0);
            assert_eq!(app.survival.inventory.slots[0], Some(ItemStack { count: 2, ..bag }));
            assert_eq!(stacks(&app), expected);
            assert_eq!(xp(&app), 3);
        }
        println!("FURNACE_Q_DROP_OK ovens=2 drops_each=5 xp_each=3 comparator=0 reopened=2");
    }

    #[test]
    fn fornalha_shift_move_entrada_combustivel_e_sobra_sem_cursor() {
        use crate::item::{ITEM_COAL, ITEM_DIAMOND, ITEM_LOG, ITEM_RAW_IRON, ITEM_SALMON};
        let mut app = App::build(AudioEngine::silent_for_test);
        for (block, kind, raw, layout) in [
            (crate::block::FURNACE, FurnaceKind::Furnace, ITEM_RAW_IRON,
                crate::hud::java_furnace_layout(1280, 720)),
            (crate::block::SMOKER, FurnaceKind::Smoker, ITEM_SALMON,
                crate::hud::furnace_layout(16.0 / 9.0)),
        ] {
            let pos = IVec3::new(4, 110, 4);
            app.world.set_block_quiet(pos, block);
            app.furnaces.insert(pos, FurnaceState::new());
            let stack = |id, count| ItemStack::new(&ItemRegistry::new(), id, count);
            app.furnaces.get_mut(&pos).unwrap().input = Some(stack(raw, 63));
            app.survival.inventory.slots.fill(None);
            app.survival.inventory.slots[10] = Some(stack(raw, 3));
            app.survival.inventory.slots[11] = Some(stack(ITEM_COAL, 9));
            app.survival.inventory.slots[12] = Some(stack(ITEM_DIAMOND, 5));
            app.cursor_stack = None;
            app.keys.insert(KeyCode::ShiftLeft);
            for i in [10, 11, 12] {
                app.mouse_ndc = center(layout.inventory[i]);
                assert_eq!(furnace_hit_test(&layout, app.mouse_ndc), Some(FurnaceHit::Inventory(i)));
                app.furnace_click_at(pos, kind, &layout, false);
                assert!(app.cursor_stack.is_none());
            }
            let f = app.furnaces[&pos];
            assert_eq!(f.input, Some(stack(raw, 64)));
            assert_eq!(f.fuel, Some(stack(ITEM_COAL, 9)));
            assert!(f.output.is_none());
            assert_eq!(app.survival.inventory.slots[10], Some(stack(raw, 2)));
            assert_eq!(app.survival.inventory.slots[0], Some(stack(ITEM_DIAMOND, 5)));
            assert!(app.survival.inventory.slots[11].is_none());
            assert!(app.survival.inventory.slots[12].is_none());
            // Madeira que serve para fabricar carvão vai à entrada da
            // fornalha, mas só é combustível do defumador.
            app.furnaces.insert(pos, FurnaceState::new());
            app.survival.inventory.slots[13] = Some(stack(ITEM_LOG, 4));
            app.mouse_ndc = center(layout.inventory[13]);
            app.furnace_click_at(pos, kind, &layout, false);
            let f = app.furnaces[&pos];
            if kind == FurnaceKind::Furnace {
                assert_eq!(f.input, Some(stack(ITEM_LOG, 4)));
                assert!(f.fuel.is_none());
            } else {
                assert_eq!(f.fuel, Some(stack(ITEM_LOG, 4)));
                assert!(f.input.is_none());
            }
            assert!(app.survival.inventory.slots[13].is_none());
        }
        println!("FURNACE_QUICK_MOVE_OK layouts=2 retained=2 recipes_unchanged=1");
    }

    #[test]
    fn painel_java_bau_duplo_clique_move_apenas_o_slot_da_metade_certa() {
        use crate::storage::{chest_block,ChestHalf,ChestPose};
        use crate::item::{ITEM_DIAMOND,ITEM_LOG};
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(42);
        let a=IVec3::new(15,81,8);
        let b=IVec3::new(16,81,8);
        let facing=ChestFacing::North;
        app.world.set_block_quiet(a,chest_block(ChestPose{facing,half:ChestHalf::Left}));
        app.world.set_block_quiet(b,chest_block(ChestPose{facing,half:ChestHalf::Right}));
        for pos in [a,b] {
            app.world.set_block_quiet(pos+IVec3::new(0,1,0),crate::block::AIR);
        }
        let log=ItemStack::new(&app.items,ITEM_LOG,5);
        let diamond=ItemStack::new(&app.items,ITEM_DIAMOND,7);
        app.chests.entry(a).or_default().slots[0]=Some(log);
        app.chests.entry(b).or_default().slots[0]=Some(diamond);
        let view=world_chest_view(&app.world,b).unwrap();
        let layout=crate::hud::java_chest_layout(1280,720,true);
        app.mouse_ndc=center(layout.chest[27]);
        app.chest_click_at(b,view,&layout,false);
        assert_eq!(app.cursor_stack,Some(diamond));
        assert_eq!(app.chests[&a].slots[0],Some(log));
        assert!(app.chests[&b].slots[0].is_none());
        app.mouse_ndc=center(layout.chest[53]);
        app.chest_click_at(b,view,&layout,false);
        assert!(app.cursor_stack.is_none());
        assert_eq!(app.chests[&b].slots[26],Some(diamond));
    }

}


#[cfg(test)]
mod dot_cidade_streaming_app {
    use std::path::PathBuf;
    use super::*;
    use crate::end_city_scene::{find_foundation, QaCity};
    use crate::save::end_city_profile::{CityProfile,QA_CITY_SLUG};

    #[test]
    #[ignore = "precisa de TECHCRAFT_TEST_END_FIXTURE apontando para o catálogo sintético"]
    fn criacao_nativa_no_menu_preserva_elitro_e_isola_legado() {
        use crate::endgame::{activate_outer_island_chests, outer_island_chest_positions};
        use crate::item_frame::FrameState;
        struct Tmp(PathBuf);
        impl Drop for Tmp {
            fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
        }
        let fixture = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_FIXTURE").expect("fixture sintética"));
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = Tmp(std::env::temp_dir().join(format!("tc-end-menu-{}-{stamp}", std::process::id())));
        let qa_root = root.0.join(shell_ui::NATIVE_CITY_QA_DIR);
        let worlds = qa_root.join(shell_ui::WORLDS_DIR);
        let unrelated = root.0.join("outros");
        let seed = 81;
        let mut app = App::build(AudioEngine::silent_for_test);
        // O mesmo JAR não ativa em pasta fora da área descartável.
        assert!(app.create_world_from_menu(&unrelated,"Fora do QA",seed,GameMode::Creative,
            Some(&qa_root),Some(&fixture),true).unwrap());
        let outside = app.current_world.as_ref().unwrap().save_path.clone();
        assert!(save::load_game(&outside).is_ok() && app.city_profile.is_none());
        // Ausência ou JAR inválido mantêm o salvamento e loot anteriores.
        assert!(app.create_world_from_menu(&worlds,"Legado",seed,GameMode::Creative,
            Some(&qa_root),Some(&root.0.join("nao-existe.jar")),false).unwrap());
        let legacy_entry = app.current_world.clone().unwrap();
        let legacy = std::fs::read(&legacy_entry.save_path).unwrap();
        assert!(save::load_game(&legacy_entry.save_path).is_ok() && app.city_profile.is_none());
        let invalid = root.0.join("invalido.jar");
        std::fs::write(&invalid,b"arquivo de teste sem ZIP").unwrap();
        assert!(app.create_world_from_menu(&worlds,"Invalido",seed,GameMode::Creative,
            Some(&qa_root),Some(&invalid),false).unwrap());
        assert!(app.city_profile.is_none());

        assert!(app.create_world_from_menu(&worlds,"Novo",seed,GameMode::Creative,
            Some(&qa_root),Some(&fixture),false).unwrap());
        let native_entry = app.current_world.clone().unwrap();
        let (profile, initial) = CityProfile::open_native(&native_entry.dir).unwrap();
        assert_eq!(initial.dimension, Dimension::Overworld);
        assert!(initial.player.unwrap().survival.mode.is_creative());
        assert!(profile.plan().ship_rewards_only());
        // Editar um chunk do mundo principal com água natural na borda
        // força o save combinado dentro do plano nativo da cidade.
        let seam = ChunkPos::new(-3, 2);
        let mut marked = crate::chunk::Chunk::new(seam);
        marked.set(15, 30, 7, crate::block::WATER);
        marked.mark_generated_aquifer(15, 30, 7);
        marked.set(8, 55, 8, crate::block::STONE);
        marked.edited = true;
        app.world.insert_chunk(marked);
        app.travel_through_final_portal();
        assert_eq!(app.world.dimension,Dimension::Final);
        assert!(app.world.has_ship_only_progression());
        let plan = app.city_profile.as_ref().unwrap().plan();
        for x in -24..=24 {
            for z in -24..=24 {
                let pos = ChunkPos::new(x,z);
                if plan.writes_in(pos)>0 { app.world.ensure_chunk(pos); }
            }
        }
        assert_eq!(app.world.item_frames().len(),1);
        assert_eq!(app.world.ship_treasures().len(),2);
        let frame = app.world.item_frames()[0];
        app.endgame.boss_defeated = true;
        app.survival.mode=GameMode::Survival;
        assert!(app.attack_ship_frame(frame.center()+frame.normal()*0.80,frame.normal()*-1.));
        assert_eq!(app.world.item_frames()[0].state,FrameState::Empty);
        assert_eq!(app.drops.iter().filter(|d| d.stack.item==ITEM_ELYTRA).count(),1);
        assert!(app.save_game());
        let (saved_profile, saved) = CityProfile::open_native(&native_entry.dir).unwrap();
        assert!(saved_profile.plan().ship_rewards_only());
        assert_eq!(saved.versao, save::SAVE_VERSION_AQUIFER_PERIMETER);
        let inactive = saved.others.iter().find(|d| d.dimension == Dimension::Overworld).unwrap();
        assert!(inactive.world.chunk(seam).unwrap().generated_aquifer_border(15, 30, 7));
        // Reabre pela mesma rotina do menu, sem passar JAR nem flag.
        app.load_save_in_preview_scope(&native_entry.save_path,None).unwrap();
        assert_eq!(app.world.item_frames()[0].state,FrameState::Empty);
        assert_eq!(app.drops.iter().filter(|d| d.stack.item==ITEM_ELYTRA).count(),1);
        app.travel_through_final_portal();
        assert_eq!(app.world.dimension,Dimension::Overworld);
        assert!(app.save_game());
        app.load_save_in_preview_scope(&native_entry.save_path,None).unwrap();
        let main_chunk = app.world.chunk(seam).unwrap();
        assert_eq!(main_chunk.get(15, 30, 7), crate::block::WATER);
        assert!(main_chunk.generated_aquifer_border(15, 30, 7));
        println!("END_NATIVE_AQUIFER_OK");
        let end = app.inactive.iter().find(|d| d.dimension==Dimension::Final).unwrap();
        assert_eq!(end.world.item_frames()[0].state,FrameState::Empty);
        assert!(end.world.has_ship_only_progression());
        let mut bad = std::fs::read(&native_entry.save_path).unwrap();
        let last=bad.len()-1;
        bad[last]^=1;
        std::fs::write(&native_entry.save_path,&bad).unwrap();
        assert!(app.load_save_in_preview_scope(&native_entry.save_path,None).is_err());
        assert_eq!(std::fs::read(&native_entry.save_path).unwrap(),bad);

        app.load_save_in_preview_scope(&legacy_entry.save_path,None).unwrap();
        app.current_world=Some(legacy_entry.clone());
        assert!(app.city_profile.is_none());
        app.travel_through_final_portal();
        assert!(!app.world.has_ship_only_progression());
        let at = outer_island_chest_positions(app.world.seed)[0];
        app.world.ensure_chunk(ChunkPos::from_world(at.x,at.z));
        let near=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
        assert_eq!(activate_outer_island_chests(app.world.seed,&app.world,&mut app.chests,
            &mut Default::default(),&app.items,near),1);
        assert!(app.chests[&at].slots.iter().flatten().any(|s|s.item==ITEM_ELYTRA));
        assert_eq!(std::fs::read(&legacy_entry.save_path).unwrap(),legacy);
        println!("END_NATIVE_MENU_OK seed={seed}");

        // Ensaio separado: menu normal e save novo sem caminho de QA.
        // A mesma instalação antes não ativa pelo simples fato de existir.
        assert!(app.create_world_from_menu(&unrelated,"Normal sem opt-in",seed,GameMode::Survival,
            None,Some(&fixture),false).unwrap());
        assert!(app.city_profile.is_none());
        let unchanged = app.current_world.as_ref().unwrap().save_path.clone();
        let unchanged_bytes = std::fs::read(&unchanged).unwrap();
        assert!(app.create_world_from_menu(&unrelated,"Normal com JAR invalido",seed,GameMode::Survival,
            None,Some(&invalid),true).unwrap());
        assert!(app.city_profile.is_none());
        let start = std::time::Instant::now();
        assert!(app.create_world_from_menu(&unrelated,"Normal com navio",seed,GameMode::Survival,
            None,Some(&fixture),true).unwrap());
        let creation_ms = start.elapsed().as_millis();
        let physical = app.current_world.clone().unwrap();
        let (profile, initial) = CityProfile::open_native(&physical.dir).unwrap();
        assert!(profile.plan().ship_rewards_only());
        assert_eq!(initial.player.unwrap().survival.mode, GameMode::Survival);
        app.load_save_in_preview_scope(&physical.save_path,None).unwrap();
        app.travel_through_final_portal();
        assert!(app.world.has_ship_only_progression());
        let plan = app.city_profile.as_ref().unwrap().plan();
        for x in -24..=24 {
            for z in -24..=24 {
                let pos = ChunkPos::new(x,z);
                if plan.writes_in(pos)>0 { app.world.ensure_chunk(pos); }
            }
        }
        assert_eq!(app.world.item_frames().len(), 1);
        assert_eq!(app.world.ship_treasures().len(), 2);
        // Usar o ataque e a coleta normais de Sobrevivência, sem atalho F7.
        let frame=app.world.item_frames()[0];
        app.endgame.boss_defeated=true;
        app.attack_cooldown=0.;
        assert!(app.attack_ship_frame(frame.center()+frame.normal()*0.80,frame.normal()*-1.));
        let where_drop=app.drops.iter().find(|d|d.stack.item==ITEM_ELYTRA).unwrap().pos;
        app.player.pos=where_drop-Vec3::new(0.,0.8,0.);
        for _ in 0..16 {
            if app.survival.inventory.count_item(ITEM_ELYTRA)>0 { break; }
            update_drops(&mut app.drops,&app.world,app.player.pos,
                &mut app.survival.inventory,&app.items,0.05);
        }
        assert_eq!(app.survival.inventory.count_item(ITEM_ELYTRA),1);
        assert!(app.drops.iter().all(|d|d.stack.item!=ITEM_ELYTRA));
        assert!(app.save_game());
        app.load_save_in_preview_scope(&physical.save_path,None).unwrap();
        assert_eq!(app.world.dimension,Dimension::Final);
        assert_eq!(app.world.item_frames()[0].state,FrameState::Empty);
        assert_eq!(app.survival.inventory.count_item(ITEM_ELYTRA),1);
        assert!(app.drops.iter().all(|d|d.stack.item!=ITEM_ELYTRA));
        println!("END_NATIVE_REWARD_OK inventario=1 moldura=vazia");
        assert_eq!(std::fs::read(&unchanged).unwrap(),unchanged_bytes);
        assert_eq!(std::fs::read(&legacy_entry.save_path).unwrap(),legacy);
        println!("END_NATIVE_NEW_WORLD_OK seed={seed} criacao_ms={creation_ms}");
    }

    #[test]
    fn cidade_app_usa_perfil_no_prime_e_salva_sem_vazar_para_mundo_normal() {
        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("tc-cidade-app-{}-{stamp}",std::process::id()));
        let worlds=root.join("mundos");
        std::fs::create_dir_all(&worlds).unwrap();
        let dir=worlds.join(QA_CITY_SLUG);
        let path=dir.join(crate::shell::WORLD_SAVE_FILE);
        let seed=19;
        let world=World::new_dimension(seed,Dimension::Final);
        let tile=IVec3::new(-1,200,-17);
        let foundation=(0..8).find_map(|island|find_foundation(world.seed,island,[1,1])).unwrap();
        let mut city=QaCity::new(world.seed,foundation);
        city.add_fixture_block(tile,crate::block::PURPUR_BLOCK);
        let pos=Vec3::new(-0.5,201.,-16.5);
        let mut survival=SurvivalState::new();
        survival.mode=GameMode::Creative;
        let player=save::PlayerSave::new(pos,0.,0.,pos,survival);
        let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras=save::SaveExtras { furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
            tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None };
        let bytes=save::game_to_bytes_dimensions(seed,&world,Some(&player),&extras,&[]);
        let plan=city.chunk_index().worker_plan();
        let saved_plan=plan.to_persisted_bytes().unwrap();
        CityProfile::create_new(&dir,&bytes,plan).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        assert!(app.load_save_in_preview_scope(&path,None).is_err());
        app.load_save_in_preview_scope(&path,Some(&root)).unwrap();
        assert_eq!(app.world.get_block(tile),crate::block::PURPUR_BLOCK);
        app.current_world=Some(WorldEntry {name:"QA".into(),slug:QA_CITY_SLUG.into(),dir:dir.clone(),
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        app.world.set_block_quiet(tile,crate::block::STONE);
        assert!(app.save_game());
        let (profile,_)=CityProfile::open(&dir).unwrap();
        assert_eq!(profile.plan().to_persisted_bytes().unwrap(),saved_plan);
        app.load_save_in_preview_scope(&path,Some(&root)).unwrap();
        assert_eq!(app.world.get_block(tile),crate::block::STONE);
        let normal=worlds.join("mundo-normal.dvxl");
        std::fs::write(&normal,bytes).unwrap();
        app.load_save_in_preview_scope(&normal,Some(&root)).unwrap();
        assert!(app.city_profile.is_none());
        assert_ne!(app.world.get_block(tile),crate::block::PURPUR_BLOCK);
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod dot_fruta_coro_app {
    use super::*;
    use crate::{block::{STONE, WATER}, chunk::{Chunk, ChunkPos}, eating::EAT_TICKS,
        item::ITEM_ENDER_PEARL, survival::MAX_HUNGER};

    fn scenario(floor: bool, mode: GameMode) -> App {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.world = World::new_dimension(24, Dimension::Final);
        for cz in -1..=0 {
            for cx in -1..=0 {
                let mut chunk = Chunk::new(ChunkPos::new(cx, cz));
                if floor {
                    for z in 0..16 {
                        for x in 0..16 { chunk.set(x, 12, z, STONE); }
                    }
                }
                app.world.insert_chunk(chunk);
            }
        }
        app.player.pos = Vec3::new(0.5, 41.75, 0.5);
        app.player.pitch = 0.7;
        app.player.vel = Vec3::new(0.2, -3.0, 0.4);
        app.fall_peak_y = 60.0;
        app.grabbed = true;
        app.ui_open = false;
        app.survival.mode = mode;
        app.survival.hunger = MAX_HUNGER;
        app.survival.inventory.selected = 0;
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_CHORUS_FRUIT, 2));
        app.survival.inventory.slots[1] = Some(ItemStack::new(&app.items, ITEM_ENDER_PEARL, 3));
        app
    }

    fn consume(app: &mut App) {
        let before = app.survival.inventory.slots[0];
        let origin = app.player.pos;
        app.mouse_right = true;
        app.use_right(true);
        assert!(app.eating.is_active());
        for _ in 1..EAT_TICKS { app.tick_eating(0.05); }
        assert_eq!(app.survival.inventory.slots[0], before);
        assert_eq!(app.player.pos, origin);
        app.tick_eating(0.05);
        assert!(!app.eating.is_active());
        assert_eq!(app.chorus_counter, 1);
    }

    #[test]
    fn fruta_coro_app_saciedade_cheia_pousa_sem_dano_e_consumo_unico() {
        let mut app = scenario(true, GameMode::Survival);
        let wet = Vec3::new(12.5, 22.0, 12.5);
        for y in 22..25 {
            app.world.set_block_quiet(IVec3::new(12, y, 12), WATER);
        }
        app.swim_audio.advance(&app.world, wet, wet + Vec3::new(0.0, 1.5, 0.0),
            Vec3::ZERO, false, 0.05);
        let health = app.survival.health;
        let pearl = app.survival.inventory.slots[1];
        consume(&mut app);
        let landing = app.player.pos;
        assert_eq!(landing.y, 13.0);
        assert_eq!(app.player.vel, Vec3::ZERO);
        assert_eq!(app.fall_peak_y, landing.y);
        for _ in 0..2 {
            assert_eq!(app.swim_audio.advance(&app.world, landing, app.player.eye(),
                Vec3::ZERO, false, 0.05), [None, None]);
        }
        for _ in 0..(2 * EAT_TICKS) { app.tick_eating(0.05); }
        assert_eq!(app.chorus_counter, 1);
        assert_eq!(app.player.pos, landing);
        assert_eq!(app.survival.inventory.slots[0].unwrap().count, 1);
        assert_eq!(app.survival.inventory.slots[1], pearl);
        assert_eq!(app.survival.health, health);
        assert_eq!(app.survival.hunger, MAX_HUNGER);
        assert!(app.endgame.projectiles.is_empty());
        assert_eq!(app.world.chunk_count(), 4);
    }

    #[test]
    fn fruta_coro_app_sem_piso_gasta_fruta_mas_nao_teleporta_nem_lanca_perola() {
        let mut app = scenario(false, GameMode::Survival);
        let (pos, velocity, peak) = (app.player.pos, app.player.vel, app.fall_peak_y);
        let health = app.survival.health;
        let pearl = app.survival.inventory.slots[1];
        consume(&mut app);
        assert_eq!((app.player.pos, app.player.vel, app.fall_peak_y), (pos, velocity, peak));
        assert_eq!(app.survival.inventory.slots[0].unwrap().count, 1);
        assert_eq!(app.survival.inventory.slots[1], pearl);
        assert_eq!(app.survival.health, health);
        assert!(app.endgame.projectiles.is_empty());
        assert_eq!(app.world.chunk_count(), 4);
    }

    #[test]
    fn fruta_coro_app_no_criativo_pousa_e_preserva_pilha() {
        let mut app = scenario(true, GameMode::Creative);
        consume(&mut app);
        assert_eq!(app.player.pos.y, 13.0);
        assert_eq!(app.survival.inventory.slots[0].unwrap().count, 2);
    }
}

#[cfg(test)]
mod dot_ovo_dragao_queda_app {
    use super::*;
    use crate::block::{AIR, DRAGON_EGG, STONE, STONE_SLAB_BOTTOM, TORCH};
    use crate::item::ITEM_DRAGON_EGG;

    fn app_with_pedestal(catcher: BlockId) -> (App, IVec3, IVec3) {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.world = World::new(81);
        app.streamer.prime(&mut app.world, ChunkPos::new(0, 0), 0);
        assert!(app.streamer.is_active(ChunkPos::new(0, 0)));
        let catch = IVec3::new(4, 210, 4);
        let pedestal = IVec3::new(4, 215, 4);
        app.world.set_block_quiet(IVec3::new(4, 209, 4), STONE);
        app.world.set_block_quiet(catch, catcher);
        app.world.set_block_quiet(pedestal, STONE);
        app.world.set_block_quiet(IVec3::new(4, 216, 4), DRAGON_EGG);
        app.drops.clear();
        app.notify_falling(pedestal);
        for _ in 0..8 { app.tick_falling(0.05); }
        assert_eq!(app.world.get_block(IVec3::new(4, 216, 4)), DRAGON_EGG);
        assert!(app.falling.active().is_empty() && app.drops.is_empty());
        (app, pedestal, catch)
    }

    #[test]
    fn ovo_dragao_em_queda_vira_um_item_sobre_tocha_ou_laje() {
        for catcher in [TORCH, STONE_SLAB_BOTTOM] {
            let (mut app, pedestal, catch) = app_with_pedestal(catcher);
            app.world.set_block_quiet(pedestal, AIR);
            app.pop_unsupported(pedestal);
            app.pop_unsupported(pedestal); // repetição não duplica agendamento
            for _ in 0..7 { app.tick_falling(0.05); }
            assert_eq!(app.falling.active().len(), 1);
            assert_eq!(app.falling.active()[0].block, DRAGON_EGG);
            assert!(app.drops.is_empty());
            for _ in 0..80 { app.tick_falling(0.05); }
            assert!(app.falling.active().is_empty());
            assert_eq!(app.world.get_block(catch), catcher);
            for dy in 1..=6 {
                assert_eq!(app.world.get_block(catch + IVec3::new(0,dy,0)), AIR);
            }
            assert_eq!(app.drops.len(), 1);
            assert_eq!(app.drops[0].stack, ItemStack::new(&app.items,ITEM_DRAGON_EGG,1));
        }
    }

    #[test]
    fn ovo_dragao_reabre_em_voo_e_assenta_uma_vez_em_piso_cheio() {
        let (mut app, pedestal, catch) = app_with_pedestal(STONE);
        app.world.set_block_quiet(pedestal, AIR);
        app.pop_unsupported(pedestal);
        for _ in 0..8 { app.tick_falling(0.05); }
        let rows = app.falling.saved_records(&app.world).unwrap();
        assert_eq!(rows.len(), 1);
        assert!(matches!(rows[0], crate::falling_blocks::FallRecord::Flying { piece, .. }
            if piece.block == DRAGON_EGG));
        assert!(app.world.set_falling_records(&rows));
        let blob = save::game_to_bytes(&app.world,None,&HashMap::new());
        let mut restored = save::game_from_bytes(&blob).unwrap();
        let saved = restored.world.take_falling_records();
        assert_eq!(saved, rows);
        app.world = restored.world;
        app.falling = crate::falling_blocks::FallingRuntime::restore(&saved).unwrap();
        for _ in 0..80 { app.tick_falling(0.05); }
        assert_eq!(app.world.get_block(catch + IVec3::new(0,1,0)), DRAGON_EGG);
        assert_eq!(app.world.get_block(pedestal + IVec3::new(0,1,0)), AIR);
        assert!(app.falling.active().is_empty() && app.drops.is_empty());
        assert!(app.falling.saved_records(&app.world).unwrap().is_empty());
    }
}

#[cfg(test)]
mod dot_ovo_dragao_interacao_app {
    use super::*;
    use crate::block::{DRAGON_EGG,STONE,LEVER_ON,piston_block,piston_info};
    use crate::item::ITEM_DRAGON_EGG;
    const EGG: IVec3 = IVec3::new(8, 212, 8);

    fn fixture(closed: bool, mode: GameMode) -> App {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.world = World::new(77);
        app.streamer.prime(&mut app.world, ChunkPos::new(0,0), 0);
        for x in 0..16 {
            for z in 0..16 {
                for y in 205..=219 {
                    let sight = x == 8 && (211..=213).contains(&y) && (9..=11).contains(&z);
                    if closed && !sight { app.world.set_block_quiet(IVec3::new(x,y,z), STONE); }
                }
            }
        }
        app.world.set_block_quiet(EGG, DRAGON_EGG);
        app.player = Player::new(Vec3::new(8.5,211.0,11.3));
        app.grabbed = true;
        app.ui_open = false;
        app.survival.mode = mode;
        app.survival.inventory.slots.fill(None);
        app
    }

    fn eggs(app: &App) -> Vec<IVec3> {
        let mut v = Vec::new();
        for x in 0..16 {
            for z in 0..16 {
                for y in 205..=219 {
                    let p = IVec3::new(x,y,z);
                    if app.world.get_block(p) == DRAGON_EGG { v.push(p); }
                }
            }
        }
        v
    }

    #[test]
    fn ovo_dragao_botoes_movem_uma_vez_sem_drop_e_sem_criar_chunk() {
        for (mode,left) in [(GameMode::Survival,true),(GameMode::Survival,false),
                            (GameMode::Creative,false)] {
            let mut app = fixture(false,mode);
            let chunks = app.world.chunk_count();
            assert!(raycast_selection(&app.world,app.player.eye(),app.player.look_dir(),6.)
                .is_some_and(|hit| hit.block == EGG));
            if left {
                app.mouse_left = true;
                app.break_tick(0.05);
            } else {
                app.use_right(true);
            }
            let placed = eggs(&app);
            assert_eq!(placed.len(),1);
            assert_ne!(placed[0], EGG);
            assert!(app.drops.is_empty());
            assert_eq!(app.world.chunk_count(), chunks);
            assert_eq!(app.egg_teleport_nonce,1);
            app.player = Player::new(Vec3::new(
                placed[0].x as f32+0.5, placed[0].y as f32-1., placed[0].z as f32+2.5));
            if left { app.break_tick(0.05); } else { app.use_right(false); }
            assert_eq!(app.egg_teleport_nonce,1);
            assert_eq!(eggs(&app),placed);
        }
    }

    #[test]
    fn ovo_dragao_sem_destino_nao_mina_em_sobrevivencia_e_criativo_quebra_sem_drop() {
        let mut app = fixture(true,GameMode::Survival);
        // A única abertura é a visão: bloqueada para teleporte ao
        // marcar o chunk como não ativo na seleção unitária isolada.
        assert!(crate::endgame::dragon_egg_destination(&app.world,EGG,1,|_|false).is_none());
        // Mantém a mira acessível, mas nega a região para destinos.
        app.streamer = ChunkStreamer::new(app.streamer.config());
        assert!(!app.streamer.is_active(ChunkPos::new(0,0)));
        app.mouse_left = true;
        for _ in 0..20 { app.break_tick(0.05); }
        assert_eq!(eggs(&app),[EGG]);
        assert_eq!(app.egg_teleport_nonce,1);
        assert!(app.drops.is_empty());
        app.survival.mode = GameMode::Creative;
        app.break_tick(0.05);
        assert!(eggs(&app).is_empty());
        assert!(app.drops.is_empty());
    }

    #[test]
    fn ovo_dragao_pistao_empurra_fileira_e_solta_um_item_uma_vez() {
        let mut app = fixture(false,GameMode::Survival);
        let base = EGG + IVec3::new(-2,0,0);
        let front = EGG + IVec3::new(-1,0,0);
        let lever = base + IVec3::new(0,0,1);
        app.world.set_block_quiet(base,piston_block(0,2));
        app.world.set_block_quiet(front,STONE);
        app.world.set_block_quiet(lever,LEVER_ON);
        app.redstone.notify(base);
        app.redstone.tick(&mut app.world,0.05);
        app.refresh_piston_edits();
        app.refresh_piston_edits();
        assert_eq!(piston_info(app.world.get_block(base)),Some((1,2)));
        assert_eq!(piston_info(app.world.get_block(front)),Some((2,2)));
        assert_eq!(app.world.get_block(EGG),STONE);
        assert!(eggs(&app).is_empty());
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack,ItemStack::new(&app.items,ITEM_DRAGON_EGG,1));
    }
}

#[cfg(test)]
mod dragon_trophy_app_tests {
    use super::*;
    use crate::block::{AIR,STONE,dragon_head_block,dragon_head_support};
    use crate::item::ITEM_DRAGON_HEAD;

    // Exercita o formato de troféu sozinho, sem depender da água
    // subterrânea da seed padrão em um chunk editado pelo cenário.
    fn trophy_app() -> App {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(81);
        app.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
        app
    }

    #[test]
    fn trofeu_recoloca_pelo_clique_remove_apoio_e_guarda_no_bau_do_ender() {
        let mut app=trophy_app();
        let wall=IVec3::new(4,210,5);
        let support=IVec3::new(4,210,4);
        for x in 3..=7 { for z in 3..=8 { app.world.set_block_quiet(IVec3::new(x,209,z),STONE); } }
        app.world.set_block_quiet(support,STONE);
        app.world.set_block_quiet(wall,AIR);
        app.world.set_block_quiet(wall+IVec3::new(0,1,0),AIR);
        app.survival.mode=GameMode::Survival;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_DRAGON_HEAD,2));
        app.player.pos=Vec3::new(4.5,210.,7.5);
        app.player.yaw=0.;
        app.player.pitch=-0.42;
        app.use_right(true);
        assert_eq!(app.world.get_block(wall),dragon_head_block(true,1));
        assert_eq!(app.survival.inventory.count_item(ITEM_DRAGON_HEAD),1);

        app.player.pos=Vec3::new(6.5,210.,7.5);
        app.player.pitch=-0.79;
        let hit=raycast(&app.world,app.player.eye(),app.player.look_dir(),5.0).unwrap();
        assert_eq!(hit.normal,IVec3::new(0,1,0));
        let floor=head_floor(&mut app,hit.block);
        assert_eq!(app.survival.inventory.count_item(ITEM_DRAGON_HEAD),0);

        app.world.set_block_quiet(support,AIR);
        app.pop_unsupported(support);
        app.pop_unsupported(support);
        assert_eq!(app.world.get_block(wall),AIR);
        assert_eq!(app.world.get_block(floor),dragon_head_block(false,1));
        assert_eq!(app.drops.len(),1);
        let dropped=app.drops.pop().unwrap().stack;
        assert_eq!(dropped.item,ITEM_DRAGON_HEAD);
        app.world.set_block_quiet(floor,AIR);
        let store=IVec3::new(6,210,4);
        app.world.set_block_quiet(store,crate::block::ENDER_CHEST);
        app.world.set_block_quiet(store+IVec3::new(0,1,0),AIR);
        app.open_ender_chest(store);
        assert_eq!(app.ender_chest_open,Some(store));
        let (layout,_)=app.chest_layout_for(false);
        let (x0,y0,x1,y1)=layout.chest[0];
        app.mouse_ndc=((x0+x1)/2.,(y0+y1)/2.);
        app.cursor_stack=Some(dropped);
        app.ui_click(false);
        assert!(app.cursor_stack.is_none());
        let snap=save::PlayerSave::new(app.player.pos,0.,0.,app.player.pos,app.survival.clone());
        let bytes=save::game_to_bytes(&app.world,Some(&snap),&HashMap::new());
        assert_eq!(save::save_version_of(&bytes),Some(save::SAVE_VERSION_DRAGON_TROPHY));
        assert!(bytes.windows(4).any(|part|part==b"END1"));
        let loaded=save::game_from_bytes(&bytes).unwrap();
        let player=loaded.player.unwrap();
        assert_eq!(player.survival.ender_storage().unwrap().slots[0],Some(dropped));
        assert_eq!(player.survival.inventory.count_item(ITEM_DRAGON_HEAD),0);
        assert!(loaded.chests.is_empty());
        assert_eq!(loaded.world.get_block(wall),AIR);
    }

    fn head_floor(app:&mut App, ground:IVec3)->IVec3 {
        let floor=ground+IVec3::new(0,1,0);
        app.use_right(true);
        assert_eq!(app.world.get_block(floor),dragon_head_block(false,1));
        floor
    }

    #[test]
    fn trofeu_quebra_uma_vez_e_persiste_com_apoio_e_inventario() {
        let mut app=trophy_app();
        let at=IVec3::new(4,210,5);
        let wall=dragon_head_block(true,1);
        let support=dragon_head_support(at,wall).unwrap();
        for x in 3..=6 { for z in 3..=8 { app.world.set_block_quiet(IVec3::new(x,209,z),STONE); } }
        app.world.set_block_quiet(support,STONE);
        app.world.set_block_quiet(at,wall);
        app.world.set_block_quiet(at+IVec3::new(0,1,0),AIR);
        let initial=save::world_to_bytes(&app.world);
        assert_eq!(save::save_version_of(&initial),Some(save::SAVE_VERSION_DRAGON_TROPHY));
        let mut app2=save::game_from_bytes(&initial).unwrap();
        assert_eq!(app2.world.get_block(at),wall);
        std::mem::swap(&mut app.world,&mut app2.world);
        app.survival.mode=GameMode::Survival;
        app.player.pos=Vec3::new(4.5,210.,7.5);
        app.player.yaw=0.;
        app.player.pitch=-0.42;
        app.grabbed=true;
        app.mouse_left=true;
        for _ in 0..36 {
            app.break_tick(0.05);
            if app.world.get_block(at)==AIR { break; }
        }
        assert_eq!(app.world.get_block(at),AIR);
        assert_eq!(app.world.get_block(support),STONE);
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack.item,ITEM_DRAGON_HEAD);
        app.pop_unsupported(support);
        assert_eq!(app.drops.len(),1);
        let trophy=app.drops.pop().unwrap().stack;
        assert!(app.survival.inventory.add(trophy,&app.items).is_none());
        let snap=save::PlayerSave::new(app.player.pos,0.,0.,app.player.pos,app.survival.clone());
        let bytes=save::game_to_bytes(&app.world,Some(&snap),&HashMap::new());
        let loaded=save::game_from_bytes(&bytes).unwrap();
        // Quebrar o troféu em Survival agora preserva o esforço no save.
        assert!(snap.survival.exhaustion > 0.0);
        assert_eq!(loaded.versao,save::SAVE_VERSION_FOOD_EXHAUSTION);
        let n=bytes.len();
        assert_eq!(u32::from_le_bytes(bytes[n-12..n-8].try_into().unwrap()),save::SAVE_VERSION_DRAGON_TROPHY);
        assert_eq!(&bytes[n-8..n-4],b"FEX1");
        let player=loaded.player.as_ref().unwrap();
        assert_eq!(player.survival.exhaustion,snap.survival.exhaustion);
        assert_eq!(player.survival.inventory.count_item(ITEM_DRAGON_HEAD),1);
        assert_eq!(loaded.world.get_block(at),AIR);
        assert_eq!(save::save_version_of(&save::world_to_bytes(&loaded.world)),Some(save::SAVE_VERSION));
    }
}

#[cfg(test)]
mod tests_flor_coro_jogavel {
    use super::*;
    use crate::{block::{AIR, CHORUS_FLOWER, CHORUS_STEM, VOID_STONE},
        item::{ITEM_ARROW,ITEM_BOW,ITEM_CHORUS_FLOWER,ITEM_DRAGON_HEAD}};

    fn arena() -> App {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new_dimension(41,Dimension::Overworld);
        app.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
        for x in 4..13 {
            for z in 4..13 {
                app.world.set_block_quiet(IVec3::new(x,159,z),STONE);
            }
        }
        app.base_seed=41;
        app.player=Player::new(Vec3::new(8.5,160.,11.5));
        app.survival.mode=GameMode::Survival;
        app.survival.inventory.slots.fill(None);
        app.screen=ShellScreen::Playing;
        app.grabbed=true;
        app.ui_open=false;
        app
    }

    fn look(app: &mut App, point: Vec3) {
        let d=point-app.player.eye();
        app.player.yaw=(-d.x).atan2(-d.z);
        app.player.pitch=d.y.atan2((d.x*d.x+d.z*d.z).sqrt());
    }

    #[test]
    fn mao_colhe_flor_replanta_na_pedra_do_end_e_reabre_com_fruta_separada() {
        let mut app=arena();
        let at=IVec3::new(8,160,8);
        let below=IVec3::new(8,159,8);
        app.world.set_block_quiet(below,VOID_STONE);
        app.world.set_block_quiet(at,CHORUS_FLOWER);
        look(&mut app,Vec3::new(8.5,160.5,8.5));
        app.mouse_left=true;
        for _ in 0..24 {
            if app.world.get_block(at)==AIR { break; }
            app.break_tick(0.05);
        }
        app.mouse_left=false;
        assert_eq!(app.world.get_block(at),AIR);
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack.item,ITEM_CHORUS_FLOWER);
        let flower=app.drops.pop().unwrap().stack;
        app.survival.inventory.slots[0]=Some(flower);
        look(&mut app,Vec3::new(8.5,159.9,8.5));
        app.world.set_block_quiet(below,STONE);
        app.use_right(true);
        assert_eq!(app.world.get_block(at),AIR);
        assert_eq!(app.survival.inventory.slots[0],Some(flower));
        app.world.set_block_quiet(below,VOID_STONE);
        app.use_right(true);
        assert_eq!(app.world.get_block(at),CHORUS_FLOWER);
        assert!(app.survival.inventory.slots[0].is_none());
        let stem=IVec3::new(7,160,8);
        app.world.set_block_quiet(stem,CHORUS_STEM);
        look(&mut app,Vec3::new(7.5,160.5,8.5));
        app.mouse_left=true;
        for _ in 0..24 {
            if app.world.get_block(stem)==AIR { break; }
            app.break_tick(0.05);
        }
        assert_eq!(app.world.get_block(stem),AIR);
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack.item,ITEM_CHORUS_FRUIT);
        app.drops.push(DroppedItem::from_block(flower,at));
        app.drops.push(DroppedItem::from_block(ItemStack::new(&app.items,ITEM_DRAGON_HEAD,1),at));
        app.world.set_drop_records(&app.drops,&app.items).unwrap();
        let save=crate::save::world_to_bytes(&app.world);
        assert_eq!(crate::save::save_version_of(&save),Some(crate::save::SAVE_VERSION_CHORUS_FLOWER));
        let restored=crate::save::game_from_bytes(&save).unwrap();
        assert_eq!(restored.world.get_block(at),CHORUS_FLOWER);
        assert_eq!(restored.world.drop_records().iter().map(|d|d.stack.item).collect::<Vec<_>>(),
            vec![ITEM_CHORUS_FRUIT,ITEM_CHORUS_FLOWER,ITEM_DRAGON_HEAD]);
    }

    #[test]
    fn bloco_de_apoio_quebrado_remove_flor_sem_gerar_colheita() {
        let mut app=arena();
        let floor=IVec3::new(8,160,8);
        let crown=floor+IVec3::new(0,1,0);
        let other=crown+IVec3::new(2,0,0);
        app.world.set_block_quiet(floor,VOID_STONE);
        app.world.set_block_quiet(crown,CHORUS_FLOWER);
        app.world.set_block_quiet(other+IVec3::new(0,-1,0),VOID_STONE);
        app.world.set_block_quiet(other,CHORUS_FLOWER);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,crate::item::ITEM_DIAMOND_PICKAXE,1));
        look(&mut app,Vec3::new(8.5,160.45,8.5));
        app.mouse_left=true;
        for _ in 0..100 {
            if app.world.get_block(floor)==AIR { break; }
            app.break_tick(0.05);
        }
        assert_eq!(app.world.get_block(floor),AIR);
        assert_eq!(app.world.get_block(crown),AIR);
        assert_eq!(app.world.get_block(other),CHORUS_FLOWER);
        app.check_chorus_neighbors(floor);
        assert!(app.drops.iter().all(|d|d.stack.item!=ITEM_CHORUS_FLOWER));
    }

    #[test]
    fn costura_adia_ate_chegar_apoio_e_nao_apaga_pelo_ar_falso() {
        let mut app=arena();
        let flower=IVec3::new(15,177,7);
        let neighbor=ChunkPos::new(1,0);
        let support=IVec3::new(16,177,7);
        app.world.set_block_quiet(flower,CHORUS_FLOWER);
        let west=flower+IVec3::new(-1,0,0);
        app.check_chorus_neighbors(west);
        app.check_chorus_neighbors(west);
        assert_eq!(app.world.get_block(flower),CHORUS_FLOWER);
        assert_eq!(app.world.take_chorus_support(neighbor),vec![flower]);
        app.check_chorus_neighbors(west);
        let mut opposite=crate::chunk::Chunk::new(neighbor);
        opposite.set(0,177,7,CHORUS_STEM);
        assert!(app.world.insert_generated_chunk(opposite));
        app.check_chorus_support_on_arrival(neighbor);
        assert_eq!(app.world.get_block(flower),CHORUS_FLOWER);
        assert!(app.world.take_chorus_support(neighbor).is_empty());
        app.world.set_block_quiet(support,AIR);
        app.check_chorus_neighbors(support);
        app.check_chorus_neighbors(support);
        assert_eq!(app.world.get_block(flower),AIR);
        assert!(app.drops.is_empty());
    }

    #[test]
    fn arco_real_colhe_flor_uma_vez_e_nao_atinge_flor_atras_da_parede() {
        let mut app=arena();
        let at=IVec3::new(8,161,8);
        let wall=IVec3::new(8,161,9);
        app.world.set_block_quiet(IVec3::new(8,160,8),CHORUS_STEM);
        app.world.set_block_quiet(at,CHORUS_FLOWER);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_BOW,1));
        app.survival.inventory.slots[9]=Some(ItemStack::new(&app.items,ITEM_ARROW,2));
        let fire=|a:&mut App| {
            look(a,Vec3::new(8.5,161.6,8.5));
            a.use_right(true);
            assert!(a.bow_draw.is_drawing());
            a.bow_draw.advance(1.,&a.survival.inventory,GameMode::Survival);
            let shot=a.bow_draw.release(&mut a.survival.inventory,GameMode::Survival,
                a.player.eye(),a.player.look_dir()).unwrap();
            a.endgame.projectiles.push(shot);
            for _ in 0..10 { a.update(0.025); }
        };
        app.world.set_block_quiet(wall,STONE);
        fire(&mut app);
        assert_eq!(app.world.get_block(at),CHORUS_FLOWER);
        assert!(app.drops.iter().all(|d|d.stack.item!=ITEM_CHORUS_FLOWER));
        app.world.set_block_quiet(wall,AIR);
        fire(&mut app);
        assert_eq!(app.world.get_block(at),AIR);
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_CHORUS_FLOWER).count(),1);
    }
}

#[cfg(test)]
mod tests_phantom_rest_app {
    use crate::save::{PlayerSave,SaveExtras};
    use super::*;
    use crate::building::WAKE_TIME;

    #[test]
    fn so_sono_real_zera_e_pausa_nao_soma_tempo() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.track_phantom_rest=true;
        app.world=World::new(71);
        app.player=Player::new(Vec3::new(7.5,161.,8.5));
        for x in 5..=10 {
            for z in 6..=11 {
                app.world.set_block_quiet(IVec3::new(x,160,z),STONE);
            }
        }
        let bed=IVec3::new(8,161,8);
        assert!(place_bed(&mut app.world,bed,0));
        app.survival.phantom_rest.advance(3599.5);
        let before=app.survival.phantom_rest;
        app.screen=ShellScreen::Paused;
        app.update(0.25);
        assert_eq!(app.survival.phantom_rest,before);
        app.screen=ShellScreen::Playing;
        app.update(0.25);
        assert_eq!(app.survival.phantom_rest.elapsed(),std::time::Duration::from_millis(3_599_750));
        let awake=app.survival.phantom_rest;
        app.day.time_of_day=0.25;
        app.try_sleep_in_bed(bed);
        assert_eq!(app.survival.phantom_rest,awake);
        app.day.time_of_day=0.75;
        let hostile=crate::mobs::Mob::new(crate::mobs::MobKind::Zombie,app.player.pos,8);
        app.mobs.push(hostile);
        app.try_sleep_in_bed(bed);
        assert_eq!(app.survival.phantom_rest,awake);
        app.mobs.clear();
        app.try_sleep_in_bed(bed);
        assert_eq!(app.survival.phantom_rest.elapsed(),std::time::Duration::ZERO);
        assert_eq!(app.day.time_of_day,WAKE_TIME);
    }

    #[test]
    fn relogio_sobrevive_a_reabertura_com_membrana_e_arquivo_antigo_comeca_zerado() {
        use crate::save::{game_from_bytes,save_version_of,SAVE_VERSION_PHANTOM_REST};
        let app=App::build(AudioEngine::silent_for_test);
        let mut p=PlayerSave::new(app.player.pos,app.player.yaw,app.player.pitch,app.spawn,app.survival.clone());
        p.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,crate::item::ITEM_PHANTOM_MEMBRANE,2));
        let extras=SaveExtras {
            furnaces:&app.furnaces,chests:&app.chests,button_timers:&HashMap::new(),
            enchanting:&app.enchanting,anvils:&app.anvils,tech:None,village:None,
            endgame:None,structures:None,brewing:None,wither:None,beacons:None,
        };
        let encode=|p:&PlayerSave| crate::save::game_to_bytes_dimensions(app.base_seed,&app.world,Some(p),&extras,&[]);
        let old=encode(&p);
        assert_eq!(game_from_bytes(&old).unwrap().player.unwrap().survival.phantom_rest.elapsed(),std::time::Duration::ZERO);
        assert_eq!(save_version_of(&old),Some(crate::save::SAVE_VERSION_ELYTRA_REPAIR));
        p.survival.phantom_rest.advance(231.125);
        let bytes=encode(&p);
        assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_PHANTOM_REST));
        let reopened=game_from_bytes(&bytes).unwrap().player.unwrap();
        assert_eq!(reopened.survival.phantom_rest,p.survival.phantom_rest);
        assert_eq!(reopened.survival.inventory.slots[0],p.survival.inventory.slots[0]);
        let mut broken=bytes;
        let n=broken.len();
        broken[n-20..n-12].fill(255);
        let crc=crate::texpack::crc32(&broken[..n-4]);
        broken[n-4..].copy_from_slice(&crc.to_le_bytes());
        assert!(matches!(game_from_bytes(&broken),Err(crate::save::SaveError::CorruptChunk)));
    }
}

#[cfg(test)]
#[path = "fishing_use_tests.rs"]
mod fishing_use_tests;

#[cfg(test)]
mod entity_scratch_test;
#[cfg(all(test, feature = "qa-entity-cull"))]
mod entity_view_test;
#[cfg(test)]
mod sheep_scene_tests;

#[cfg(test)]
mod rain_cpu_compare;

#[cfg(test)]
mod tests_livro_encantado {
    use super::*;
    use crate::enchant::Enchantment;
    use crate::item::{ITEM_BOOK, ITEM_ENCHANTED_BOOK, ITEM_IRON_PICKAXE, ITEM_IRON_SWORD};

    fn tap(app: &mut App, rect: (f32, f32, f32, f32)) {
        app.mouse_ndc = ((rect.0 + rect.2) / 2., (rect.1 + rect.3) / 2.);
        app.ui_click(false);
    }

    #[test]
    fn mesa_encanta_um_livro_e_bigorna_aplica_um_livro_sem_perder_dados() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.world = World::new(42);
        app.survival = SurvivalState::new();
        app.survival.experience.add(200);
        let pos = IVec3::new(8, 81, 8);
        app.player = Player::new(Vec3::new(8.5, 80., 11.5));
        app.world.set_block_quiet(pos, crate::block::ENCHANTING_TABLE);
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_BOOK, 3));
        app.survival.inventory.slots[1] = Some(ItemStack::new(&app.items, ITEM_LAPIS, 2));
        app.use_right(true);
        assert_eq!(app.enchant_open, Some(pos));
        let (layout, _) = app.enchant_layout_for();
        for (i, slot) in [layout.item, layout.lapis].into_iter().enumerate() {
            tap(&mut app, layout.inventory[i]);
            tap(&mut app, slot);
            if i == 0 {
                assert_eq!(app.cursor_stack.unwrap().count, 2);
                tap(&mut app, layout.inventory[i]);
                let rect = layout.inventory[i];
                app.mouse_ndc = ((rect.0 + rect.2) / 2., (rect.1 + rect.3) / 2.);
                app.ui_click(true); // pega 1 dos outros 2
                assert_eq!(app.cursor_stack.unwrap().count, 1);
                tap(&mut app, layout.item);
                assert_eq!(app.enchanting[&pos].item.unwrap().count, 1);
                assert_eq!(app.cursor_stack.unwrap().count, 1);
                tap(&mut app, layout.inventory[i]);
            }
        }
        // A bancada escolhe um estado conhecido do jogador, não injeta
        // o livro: ele precisa sair da própria mesa e entrar na bigorna.
        let plain = app.enchanting[&pos].item.unwrap();
        app.survival.enchant_seed = (0..256u64).find(|&seed| {
            enchant_options(seed,pos,plain,0,&app.items).iter()
                .any(|option| option.slot == 0 && option.result.level(Enchantment::Efficiency) > 0)
        }).expect("uma oferta de Eficiência para o livro de QA");
        let before = app.survival.experience.level;
        tap(&mut app, layout.options[0]);
        let brewed = app.enchanting[&pos].item.unwrap();
        assert_eq!(brewed.item, ITEM_ENCHANTED_BOOK);
        assert_eq!(brewed.count, 1);
        assert!(!brewed.enchants.is_empty());
        assert_eq!(app.survival.experience.level, before - 1);
        assert!(app.close_ui_key(KeyCode::Escape));
        assert_eq!(app.survival.inventory.count_item(ITEM_BOOK), 2);
        assert_eq!(app.survival.inventory.count_item(ITEM_LAPIS), 1);
        assert!(app.survival.inventory.slots.contains(&Some(brewed)));

        app.world.set_block_quiet(pos, crate::block::ANVIL);
        let mut pick = ItemStack::new(&app.items, ITEM_IRON_PICKAXE, 1);
        pick.durability = Some(137);
        pick.name = crate::item::ItemName::new("Pico");
        let book_slot = app.survival.inventory.slots.iter().position(|s| *s == Some(brewed)).unwrap();
        assert_ne!(book_slot, 5);
        let efficiency = brewed.enchants.level(Enchantment::Efficiency);
        assert!(efficiency > 0);
        app.survival.inventory.slots[5] = Some(pick);
        app.use_right(true);
        assert_eq!(app.anvil_open, Some(pos));
        let (layout, _) = app.anvil_layout_for();
        for (index, slot) in [(5, layout.left), (book_slot, layout.right)] {
            tap(&mut app, layout.inventory[index]);
            tap(&mut app, slot);
        }
        let recipe = app.anvils[&pos].preview(&app.items).unwrap();
        assert!(recipe.level_cost > 0);
        let xp = app.survival.experience.level;
        tap(&mut app, layout.output);
        let out = app.cursor_stack.unwrap();
        assert_eq!(out.enchants.level(Enchantment::Efficiency), efficiency);
        assert_eq!(out.durability, Some(137));
        assert_eq!(out.name, pick.name);
        assert_eq!(app.survival.experience.level, xp - recipe.level_cost);
        assert!(app.anvils[&pos].left.is_none());
        assert!(app.anvils[&pos].right.is_none());
        // Segundo clique não tem resultado para consumir.
        tap(&mut app, layout.inventory[5]);
        tap(&mut app, layout.output);
        assert!(app.cursor_stack.is_none());
        assert_eq!(app.survival.experience.level, xp - recipe.level_cost);
        assert!(app.close_ui_key(KeyCode::Escape));

        let player = crate::save::PlayerSave::new(
            app.player.pos, app.player.yaw, app.player.pitch, app.player.pos, app.survival.clone(),
        );
        let saves = crate::save::game_to_bytes_extras(
            &app.world, Some(&player), &crate::save::SaveExtras {
                furnaces: &app.furnaces, chests: &app.chests, button_timers: app.redstone.button_timers(),
                enchanting: &app.enchanting, anvils: &app.anvils, tech: None, village: None,
                endgame: None, structures: None, brewing: None, wither: None, beacons: None,
            },
        );
        let saved = crate::save::game_from_bytes(&saves).unwrap().player.unwrap().survival;
        assert_eq!(saved.inventory.slots[5], Some(out));
        assert_eq!(saved.inventory.count_item(ITEM_ENCHANTED_BOOK), 0);
        assert_eq!(saved.inventory.count_item(ITEM_BOOK), 2);
        assert_eq!(saved.inventory.count_item(ITEM_IRON_PICKAXE), 1);
        assert_eq!(saved.experience.level, xp - recipe.level_cost);
        println!("ENCHANT_BOOK_CHAIN_OK book_made=1 book_used=1 book_left=0 tool=1 reopened=1");
    }

    #[test]
    fn bigorna_shift_saida_so_consome_com_destino_para_o_resultado() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.world = World::new(42);
        app.survival = SurvivalState::new();
        app.survival.experience.add(200);
        app.survival.use_counter = 1;
        let pos = IVec3::new(8, 81, 8);
        app.player = Player::new(Vec3::new(8.5, 80., 11.5));
        app.world.set_block_quiet(pos, crate::block::ANVIL);
        app.use_right(true);
        assert_eq!(app.anvil_open, Some(pos));
        let (layout, _) = app.anvil_layout_for();
        let filler = ItemStack::new(&app.items, crate::item::ITEM_STONE, 64);
        app.survival.inventory.slots.fill(Some(filler));
        let mut pick = ItemStack::new(&app.items, ITEM_IRON_PICKAXE, 1);
        pick.durability = Some(137);
        pick.name = crate::item::ItemName::new("Pico");
        let mut book = ItemStack::new(&app.items, ITEM_ENCHANTED_BOOK, 1);
        book.enchants.set(Enchantment::Efficiency, 2);
        let input = AnvilState { left: Some(pick), right: Some(book), rename: String::new() };
        let expected = input.preview(&app.items).unwrap();
        app.anvils.insert(pos, input.clone());
        let xp = app.survival.experience.clone();
        app.keys.insert(KeyCode::ShiftLeft);
        tap(&mut app, layout.output);
        assert_eq!(app.anvils[&pos], input, "mochila cheia não deve consumir a operação");
        assert_eq!(app.survival.experience, xp);
        assert_eq!(app.survival.use_counter, 1);
        assert_eq!(app.world.get_block(pos), crate::block::ANVIL);
        assert!(app.cursor_stack.is_none() && app.drops.is_empty());
        assert!(app.survival.inventory.slots.iter().all(|s| *s == Some(filler)));

        app.survival.inventory.slots[35] = None;
        tap(&mut app, layout.output);
        assert_eq!(app.survival.inventory.slots[35], Some(expected.output));
        assert_eq!(app.survival.experience.level, xp.level - expected.level_cost);
        assert!(app.anvils[&pos].left.is_none() && app.anvils[&pos].right.is_none());
        assert!(app.cursor_stack.is_none() && app.drops.is_empty());
        assert_eq!(app.survival.use_counter, 2);
        tap(&mut app, layout.output);
        assert_eq!(app.survival.use_counter, 2);
        assert_eq!(app.survival.inventory.count_item(ITEM_IRON_PICKAXE), 1);
        assert_eq!(app.survival.inventory.slots[35], Some(expected.output));
        println!("ANVIL_QUICK_MOVE_OK full_preserved=1 output=1 xp_cost={} cursor_empty=1", expected.level_cost);
    }

    #[test]
    fn bigorna_nao_gasta_livro_incompativel_ou_quando_falta_experiencia() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.world = World::new(42);
        app.survival = SurvivalState::new();
        let pos = IVec3::new(8, 81, 8);
        app.player = Player::new(Vec3::new(8.5, 80., 11.5));
        app.world.set_block_quiet(pos, crate::block::ANVIL);
        let mut book = ItemStack::new(&app.items, ITEM_ENCHANTED_BOOK, 1);
        book.enchants.set(Enchantment::Sharpness, 2);
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_IRON_PICKAXE, 1));
        app.survival.inventory.slots[1] = Some(book);
        app.survival.inventory.slots[2] = Some(ItemStack::new(&app.items, ITEM_IRON_SWORD, 1));
        app.use_right(true);
        assert_eq!(app.anvil_open, Some(pos));
        let (layout, _) = app.anvil_layout_for();
        for (index, slot) in [(0, layout.left), (1, layout.right)] {
            tap(&mut app, layout.inventory[index]);
            tap(&mut app, slot);
        }
        assert!(app.anvils[&pos].preview(&app.items).is_none());
        tap(&mut app, layout.output);
        assert_eq!(app.anvils[&pos].right, Some(book));
        assert!(app.cursor_stack.is_none());
        tap(&mut app, layout.inventory[2]);
        tap(&mut app, layout.left);
        tap(&mut app, layout.inventory[0]);
        assert!(app.anvils[&pos].preview(&app.items).is_some());
        tap(&mut app, layout.output);
        assert_eq!(app.anvils[&pos].right, Some(book));
        assert_eq!(app.anvils[&pos].left.unwrap().item, ITEM_IRON_SWORD);
        assert_eq!(app.survival.experience.level, 0);
        assert!(app.cursor_stack.is_none());
    }
}

#[cfg(test)]
#[test]
fn clique_no_catalogo_criativo_pega_o_nivel_exibido_do_livro() {
    use crate::{enchant::Enchantment, item::ITEM_ENCHANTED_BOOK};
    let mut app = App::build(AudioEngine::silent_for_test);
    app.survival.mode = GameMode::Creative;
    app.screen = ShellScreen::Playing;
    app.open_ui(2,2);
    let rect = creative_layout(app.aspect()).catalog[0];
    app.mouse_ndc = ((rect.0+rect.2)*0.5,(rect.1+rect.3)*0.5);
    app.switch_creative_tab(crate::hud::CreativeTab::Search, false);
    app.creative_search = "afiacao iv".into();
    app.creative_click(false);
    let book = app.cursor_stack.unwrap();
    assert_eq!(book.item, ITEM_ENCHANTED_BOOK);
    assert_eq!(book.enchants.level(Enchantment::Sharpness), 4);
    app.creative_search = "eficiencia v".into();
    app.creative_click(true);
    let book = app.cursor_stack.unwrap();
    assert_eq!(book.item, ITEM_ENCHANTED_BOOK);
    assert_eq!(book.count, 1);
    assert_eq!(book.enchants.level(Enchantment::Efficiency), 5);
    assert_eq!(book.enchants.level(Enchantment::Sharpness), 0);
}

#[cfg(test)]
mod golden_apple_app_test {
    use super::*;
    use crate::{alchemy::EffectKind,eating::EAT_TICKS,item::ITEM_GOLDEN_APPLE};

    #[test]
    fn maca_dourada_no_app_consumida_com_barra_de_vida_cheia() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(8);
        app.player.pos=Vec3::new(0.5,150.,0.5);
        app.player.pitch=0.9;
        app.grabbed=true; app.ui_open=false; app.mouse_right=true;
        app.survival.mode=GameMode::Survival;
        app.survival.inventory.selected=0;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_GOLDEN_APPLE,1));
        app.use_right(true);
        assert!(app.eating.is_active());
        for _ in 1..EAT_TICKS {app.tick_eating(0.05);}
        assert_eq!(app.survival.absorption(),0.);
        app.tick_eating(0.05);
        assert_eq!(app.survival.absorption(),4.);
        assert!(app.survival.inventory.slots[0].is_none());
        let _=app.survival.damage_reduced(3.,&app.items);
        assert_eq!(app.survival.absorption(),1.);
        assert_eq!(app.survival.health,20.);
        assert!(app.survival.effects.has(EffectKind::Absorption));
        println!("ABSORPTION_APP_OK ate=1 shield_after_hit=1 normal_health=20");
    }
}

#[cfg(test)]
mod pufferfish_app_test {
    use super::*;
    use crate::{alchemy::EffectKind,eating::EAT_TICKS,item::{ITEM_PUFFERFISH,ITEM_MILK_BUCKET,ITEM_BUCKET}};
    #[test]
    fn baiacu_no_app_distorce_cena_e_leite_retorna_a_projecao() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(7);
        app.goto(ShellScreen::Playing);
        app.player.pos=Vec3::new(0.5,150.,0.5);
        app.player.pitch=0.9;
        app.grabbed=true; app.ui_open=false; app.mouse_right=true;
        app.survival.mode=GameMode::Survival;
        app.survival.hunger=10.;
        app.survival.saturation=0.;
        app.survival.inventory.selected=0;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_PUFFERFISH,1));
        let before=app.world_projection(16./9.,128.);
        let pos=app.player.pos;let dir=app.player.look_dir();
        app.use_right(true);
        assert!(app.eating.is_active());
        for _ in 1..EAT_TICKS {app.tick_eating(0.05);}
        assert!(app.survival.effects.is_empty());
        app.tick_eating(0.05);
        assert!(app.survival.inventory.slots[0].is_none());
        assert!(app.survival.effects.has(EffectKind::Nausea));
        for _ in 0..150 {app.tick_survival_effects(0.05);}
        assert_ne!(app.world_projection(16./9.,128.),before);
        assert_eq!(app.player.pos,pos);
        assert_eq!(app.player.look_dir(),dir);
        assert!(app.survival.health<20.);
        app.mouse_right=false;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_MILK_BUCKET,1));
        app.mouse_right=true;
        app.use_right(true);
        for _ in 0..34 {app.drink_tick(0.05);}
        assert_eq!(app.survival.inventory.slots[0].unwrap().item,ITEM_BUCKET);
        assert!(app.survival.effects.is_empty());
        for _ in 0..21 {app.tick_survival_effects(0.05);}
        assert_eq!(app.world_projection(16./9.,128.),before);
        println!("PUFFER_APP_OK ate=1 warped=1 milk=1 projection_restored=1 physics_unchanged=1");
    }
}

#[cfg(test)]
mod general_item_frame_app_test {
    use super::*;
    use crate::{item::{ITEM_ITEM_FRAME,ITEM_STICK},item_frame::{ItemFrame,FrameState}};
    #[test]
    fn moldura_geral_cliques_consumo_rotacao_golpe_e_save(){
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(22);
        let support=IVec3::new(8,160,8);
        app.world.set_block_quiet(support,STONE);
        let frame=ItemFrame::placed(support+IVec3::new(0,0,1),IVec3::new(0,0,1)).unwrap();
        app.player=Player::new(Vec3::new(8.5,159.,11.5));
        let diff=frame.center()-app.player.eye();
        app.player.yaw=0.;
        app.player.pitch=diff.y.atan2(diff.z.abs());
        app.survival.mode=GameMode::Survival;
        app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_ITEM_FRAME,2));
        app.use_right(true);
        assert_eq!(app.world.item_frames(),&[frame]);
        assert_eq!(app.survival.inventory.slots[0].unwrap().count,1);
        let mut empty_geometry=Vec::new();
        app.ship_frame_vertices(&mut empty_geometry,None);
        assert!(!empty_geometry.is_empty());
        let mut stick=ItemStack::new(&app.items,ITEM_STICK,11);
        stick.name=crate::item::ItemName::new("quadro");
        app.survival.inventory.slots[0]=Some(stick);
        app.use_right(true);
        assert_eq!(app.survival.inventory.slots[0].unwrap().count,10);
        stick.count=1;
        assert_eq!(app.world.item_frames()[0].content,Some(stick));
        let geometry=|app:&App|{
            let mut v=Vec::new();app.ship_frame_vertices(&mut v,None);
            v.into_iter().map(|v|(v.position.map(f32::to_bits),v.tile)).collect::<Vec<_>>()
        };
        let initial=geometry(&app);
        assert!(initial.len()>empty_geometry.len());
        for rot in 1..=8 {
            app.use_right(true);
            assert_eq!(app.world.item_frames()[0].rotation,rot%8);
            if rot==1{assert_ne!(geometry(&app),initial);}
        }
        assert_eq!(geometry(&app),initial);
        println!("GENERAL_FRAME_APP_GEOM_OK content=1 rotation=1 cycle=1");
        let bytes=save::world_to_bytes(&app.world);
        app.world=save::game_from_bytes(&bytes).unwrap().world;
        assert_eq!(app.world.item_frames()[0].content,Some(stick));
        app.mouse_left=true;
        app.break_tick(0.05);
        assert_eq!(app.world.item_frames()[0].state,FrameState::Empty);
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack,stick);
        app.break_tick(0.5); // manter botão não quebra moldura vazia
        assert_eq!(app.drops.len(),1);
        app.mouse_left=false;app.break_tick(0.05);
        app.mouse_left=true;app.break_tick(0.05);
        assert!(app.world.item_frames().is_empty());
        assert_eq!(app.drops.len(),2);
        assert_eq!(app.drops[1].stack.item,ITEM_ITEM_FRAME);
        println!("GENERAL_FRAME_APP_OK placed=1 inserted=1 rotations=8 held_attack_no_repeat=1 reopens=1 recovered=2");
    }

    #[test]
    fn moldura_criativo_nao_consumir_nem_dropar(){
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(22);
        let support=IVec3::new(8,160,8);
        app.world.set_block_quiet(support,STONE);
        let frame=ItemFrame::placed(support+IVec3::new(0,0,1),IVec3::new(0,0,1)).unwrap();
        app.player=Player::new(Vec3::new(8.5,159.,11.5));
        let diff=frame.center()-app.player.eye();
        app.player.yaw=0.;app.player.pitch=diff.y.atan2(diff.z.abs());
        app.survival.mode=GameMode::Creative;
        app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_ITEM_FRAME,2));
        app.use_right(true);
        assert_eq!(app.world.item_frames(),&[frame]);
        assert_eq!(app.survival.inventory.slots[0].unwrap().count,2);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_STICK,11));
        app.use_right(true);
        assert_eq!(app.survival.inventory.slots[0].unwrap().count,11);
        assert_eq!(app.world.item_frames()[0].content.unwrap().count,1);
        assert!(app.attack_ship_frame(app.player.eye(),app.player.look_dir()));
        assert_eq!(app.world.item_frames()[0].state,FrameState::Empty);
        app.attack_cooldown=0.;
        assert!(app.attack_ship_frame(app.player.eye(),app.player.look_dir()));
        assert!(app.world.item_frames().is_empty());
        assert!(app.drops.is_empty());
        println!("GENERAL_FRAME_CREATIVE_OK consumed=0 dropped=0 removed=1");
    }
}

#[cfg(test)]
mod armor_hud_app_test {
    use super::*;
    use crate::{item::ITEM_IRON_CHESTPLATE,hud::{HeartStyle,SurvivalHudCache}};
    #[test]
    fn armadura_vestida_no_app_alimenta_indicador_real() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(9);
        app.goto(ShellScreen::Playing);
        app.player.pos=Vec3::new(0.5,150.,0.5);
        app.player.pitch=0.9;
        app.grabbed=true;app.ui_open=false;app.survival.mode=GameMode::Survival;
        app.survival.inventory.selected=0;
        let mut cache=SurvivalHudCache::default();
        let slots=[SlotView::default();9];
        let draw=|cache:&mut SurvivalHudCache,app:&App|cache.build(16./9.,0,slots,app.survival.health,
            app.survival.hunger,None,false,0.,0,0.,false,app.survival.absorption(),app.survival.armor_points(&app.items),
            HeartStyle::for_effects(&app.survival.effects),None);
        let before=draw(&mut cache,&app);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_IRON_CHESTPLATE,1));
        app.use_right(true);
        assert_eq!(app.survival.armor_points(&app.items),6);
        assert!(app.survival.inventory.slots[0].is_none());
        let dressed=draw(&mut cache,&app);assert!(dressed.len()>before.len());
        app.survival.effects.apply(EffectKind::Poison,0,5.);
        let poisoned=draw(&mut cache,&app);assert_ne!(dressed,poisoned);
        app.survival.effects.clear();app.survival.armor=[None;4];
        assert_eq!(draw(&mut cache,&app),before);
        println!("ARMOR_HUD_APP_OK equipped=6 poison=1 removed=0 original_restored=1");
    }
}

#[cfg(test)]
mod item_frame_damage_app_test{
    use super::*;
    use crate::{item::{ITEM_BOW,ITEM_ARROW,ITEM_ITEM_FRAME,ITEM_STICK},item_frame::{FrameState,ItemFrame}};
    fn fixture(mode:GameMode)->(App,ItemFrame,ItemStack){
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(24);
        let support=IVec3::new(8,160,8);
        app.world.set_block_quiet(support,crate::block::BEDROCK);
        app.world.set_block_quiet(IVec3::new(2,159,2),STONE);
        app.player=Player::new(Vec3::new(2.5,160.,2.5));
        app.fall_peak_y=160.;
        app.survival.mode=mode;app.screen=ShellScreen::Playing;
        let frame=ItemFrame::placed(support+IVec3::new(0,0,1),IVec3::new(0,0,1)).unwrap();
        assert!(app.world.place_item_frame(frame));
        let mut stack=ItemStack::new(&app.items,ITEM_STICK,1);
        stack.name=crate::item::ItemName::new("troféu");
        assert!(app.world.insert_frame_item(frame,stack,&app.items));
        (app,frame,stack)
    }
    fn fire(app:&mut App,frame:ItemFrame){
        // Mesmo ciclo de munição/arco da interface; o ponto de
        // lançamento isolado elimina mira/gravidade do fixture.
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_BOW,1));
        app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_ARROW,3));
        app.survival.inventory.selected=0;
        let mut bow=crate::bow::BowDraw::default();
        let inv=&mut app.survival.inventory;
        let mode=app.survival.mode;
        assert!(bow.begin(inv,mode));
        bow.advance(1.,inv,mode);
        let origin=frame.center()+frame.normal()*1.0;
        let p=bow.release(inv,mode,origin,frame.normal()*-1.).unwrap();
        assert_eq!(inv.slots[1].unwrap().count,if mode.is_creative(){3}else{2});
        app.endgame.projectiles.push(p);
        app.update(0.05);
        assert!(app.endgame.projectiles.iter().all(|p|p.kind!=ProjectileKind::PlayerArrow));
    }
    #[test]
    fn flecha_atinge_moldura_antes_bloco_e_dropa_um_por_golpe(){
        let (mut app,frame,stack)=fixture(GameMode::Survival);
        fire(&mut app,frame);
        assert_eq!(app.world.item_frames()[0].state,FrameState::Empty);
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack,stack);
        fire(&mut app,frame);
        assert!(app.world.item_frames().is_empty());
        assert_eq!(app.drops.len(),2);
        assert_eq!(app.drops[1].stack.item,ITEM_ITEM_FRAME);
        assert_eq!(app.world.get_block(frame.support()),crate::block::BEDROCK);
        app.update(0.05);assert_eq!(app.drops.len(),2);
        let dir=std::env::temp_dir().join(format!("techcraft-frame-damage-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path=dir.join("mundo.dvxl");
        app.current_world=Some(crate::shell::WorldEntry{name:"QA moldura".into(),slug:"qa-frame-damage".into(),dir:dir.clone(),
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        assert!(app.save_game());
        let mut reopened=App::build(AudioEngine::silent_for_test);
        reopened.load_save_from(&path).unwrap();
        assert!(reopened.world.item_frames().is_empty());
        assert_eq!(reopened.drops.len(),2);
        assert_eq!(reopened.drops[0].stack,stack);
        assert_eq!(reopened.drops[1].stack.item,ITEM_ITEM_FRAME);
        std::fs::remove_dir_all(dir).unwrap();
        println!("FRAME_ARROW_APP_OK fired=2 content=1 frame=1 support=1 reopened=1 duplication=0");
    }
    #[test]
    fn tnt_dano_direto_com_apoio_protegido_e_controle_criativo(){
        for mode in [GameMode::Survival,GameMode::Creative]{
            let (mut app,frame,stack)=fixture(mode);
            let other_support=IVec3::new(14,160,2);
            app.world.set_block_quiet(other_support,crate::block::BEDROCK);
            let other=ItemFrame::placed(other_support+IVec3::new(0,0,1),IVec3::new(0,0,1)).unwrap();
            assert!(app.world.place_item_frame(other));
            let tnt=IVec3::new(8,160,11);
            app.world.set_block_quiet(tnt,crate::block::TNT);
            app.detonate_from(tnt,mode.is_creative());
            assert_eq!(app.world.get_block(frame.support()),crate::block::BEDROCK);
            assert_eq!(app.world.item_frames(),&[other]);
            let drops=app.drops.iter().filter(|d|d.stack.item==ITEM_ITEM_FRAME||d.stack==stack).count();
            assert_eq!(drops,if mode.is_creative(){0}else{2});
            app.detonate_from(tnt,mode.is_creative());
            assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_ITEM_FRAME||d.stack==stack).count(),drops);
        }
        let (mut sandbox,frame,_) = fixture(GameMode::Creative);
        fire(&mut sandbox,frame);
        assert!(sandbox.drops.is_empty());
        assert_eq!(sandbox.world.item_frames()[0].state,FrameState::Empty);
        fire(&mut sandbox,frame);assert!(sandbox.world.item_frames().is_empty());
        assert!(sandbox.drops.is_empty());
        println!("FRAME_BLAST_APP_OK protected_support=2 survival_drops=2 creative_drops=0 creative_arrows=2 repeat=0");
    }
    #[test]
    fn explosao_navio_deixa_tombstone_e_esqueleto_nao_e_jogador_criativo(){
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new_dimension(24,Dimension::Final);
        let f=ItemFrame::from_ship_marker(IVec3::new(8,160,8),1);
        app.world.set_block_quiet(f.support(),crate::block::BEDROCK);
        assert!(app.world.register_ship_frame(f));
        app.survival.mode=GameMode::Creative;app.screen=ShellScreen::Playing;
        app.world.set_block_quiet(IVec3::new(2,159,2),STONE);
        app.player=Player::new(Vec3::new(2.5,160.,2.5));app.fall_peak_y=160.;
        let p=Projectile::new(ProjectileKind::SkeletonArrow,f.center()+f.normal()*1.,f.normal()*-30.,4.);
        app.endgame.projectiles.push(p);
        app.update(0.05);
        assert_eq!(app.world.item_frames()[0].state,FrameState::Empty);
        assert_eq!(app.drops.len(),1);assert_eq!(app.drops[0].stack.item,crate::item::ITEM_ELYTRA);
        app.creeper_blast(f.center()+f.normal()*2.);
        assert_eq!(app.world.get_block(f.support()),crate::block::BEDROCK);
        assert_eq!(app.world.item_frames()[0].state,FrameState::Removed);
        assert_eq!(app.drops.len(),2);assert_eq!(app.drops[1].stack.item,ITEM_ITEM_FRAME);
        let mut reopened=save::game_from_bytes(&save::world_to_bytes(&app.world)).unwrap().world;
        assert_eq!(reopened.item_frames()[0].state,FrameState::Removed);
        assert!(!reopened.register_ship_frame(f));
        let replacement=ItemFrame::placed(f.at,IVec3::new(f.at.x-f.support().x,f.at.y-f.support().y,f.at.z-f.support().z)).unwrap();
        assert!(reopened.place_item_frame(replacement));
        assert!(!reopened.take_frame_elytra(f.at));
        assert_eq!(reopened.item_frames().iter().filter(|f|f.state==FrameState::Empty).count(),1);
        println!("FRAME_HOSTILE_APP_OK skeleton=1 creeper=1 support=1 tombstone=1 replace=1 elytra_duplicate=0");
    }
}

#[cfg(test)]
mod squid_app_candidate_tests{
    use super::*;
    use crate::{item::{ITEM_DIAMOND_SWORD,ITEM_INK_SAC,ITEM_GLOW_INK_SAC},mobs::MobKind};
    #[test]
    fn aquario_descartavel_lula_usa_combate_loot_e_reabre(){
        let (world,mobs,start)=crate::squid::qa_arena();
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=world;app.mobs=mobs;app.screen=ShellScreen::Playing;
        app.survival.mode=GameMode::Survival;app.spawn=start;
        let normal=app.mobs[0];
        let glow=app.mobs[1];
        let mut v1=Vec::new();let mut v2=Vec::new();
        app.mob_vertices(&mut v1,&normal);app.mob_vertices(&mut v2,&glow);
        assert_eq!(v1.len(),9*36);assert_eq!(v2.len(),v1.len());
        assert!(v1.iter().all(|v|v.tile==crate::texture::TILE_SQUID_SHEET as u32));
        assert!(v2.iter().all(|v|v.tile==crate::texture::TILE_GLOW_SQUID_SHEET as u32&&v.light[1]==1.));
        assert_eq!(app.world.get_light(glow.pos.block_pos()),(0,0));
        let aim=|a:&mut App,kind:MobKind|{
            let target=a.mobs.iter().find(|m|m.kind==kind).unwrap().pos+Vec3::new(0.,0.4,0.);
            a.player=Player::new(Vec3::new(target.x,target.y-0.8,target.z+1.7));
            let d=target-a.player.eye();
            a.player.yaw=0.;
            a.player.pitch=d.y.atan2(-d.z);
            a.attack_cooldown=0.;
        };
        aim(&mut app,MobKind::Squid);
        assert!(app.attack_tick());
        assert_eq!(app.mobs.iter().find(|m|m.kind==MobKind::Squid).unwrap().health,9.);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_DIAMOND_SWORD,1));
        for _ in 0..2{aim(&mut app,MobKind::Squid);assert!(app.attack_tick());}
        assert_eq!(app.mobs.len(),1);assert_eq!(app.mobs[0].kind,MobKind::GlowSquid);
        let ink=app.drops.iter().find(|d|d.stack.item==ITEM_INK_SAC).unwrap().stack;
        assert!((1..=3).contains(&ink.count));
        let dir=std::env::temp_dir().join(format!("techcraft-squid-app-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
        app.current_world=Some(crate::shell::WorldEntry{name:"QA lulas".into(),slug:"qa-lulas".into(),dir:dir.clone(),
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        assert!(app.save_game());
        let mut restored=App::build(AudioEngine::silent_for_test);
        restored.load_save_from(&path).unwrap();
        assert_eq!(restored.mobs.iter().filter(|m|m.kind.is_squid()).count(),1);
        assert_eq!(restored.drops.iter().filter(|d|d.stack.item==ITEM_INK_SAC).count(),1);
        for _ in 0..2{aim(&mut restored,MobKind::GlowSquid);assert!(restored.attack_tick());}
        assert_eq!(restored.mobs.iter().filter(|m|m.kind.is_squid()).count(),0);
        assert!(restored.drops.iter().any(|d|d.stack.item==ITEM_GLOW_INK_SAC));
        std::fs::remove_dir_all(dir).unwrap();
        println!("SQUID_APP_OK ordinary=1 glowing=1 ink_types=2 vertices_each=324 reopened=1 darkness=1");
    }
}

#[cfg(test)]
mod glow_frame_app_tests{
    use super::*;
    use crate::{item::{ITEM_GLOW_ITEM_FRAME,ITEM_ITEM_FRAME,ITEM_STICK},item_frame::ItemFrame};
    #[test]
    fn moldura_luminosa_coloca_roda_e_ilumina_so_entidade(){
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(63);
        let support=IVec3::new(8,160,8);
        app.world.set_block_quiet(support,STONE);
        app.world.set_block_quiet(support+IVec3::new(2,0,0),STONE);
        let n=IVec3::new(0,0,1);
        let glow=ItemFrame::placed_variant(support+n,n,true).unwrap();
        let normal=ItemFrame::placed(support+IVec3::new(2,0,0)+n,n).unwrap();
        app.survival.mode=GameMode::Survival;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
        let aim=|a:&mut App,f:ItemFrame|{
            let p=f.center();
            a.player=Player::new(Vec3::new(p.x,159.,p.z+2.));
            let v=p-a.player.eye();
            a.player.yaw=0.;a.player.pitch=v.y.atan2(-v.z);
        };
        for f in [glow,normal]{
            aim(&mut app,f);
            app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,f.item_id(),1));
            app.use_right(true);assert!(app.survival.inventory.slots[0].is_none());
            app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_STICK,2));
            app.use_right(true);assert_eq!(app.survival.inventory.slots[0].unwrap().count,1);
            app.use_right(true);
        }
        assert_eq!(app.world.item_frames().len(),2);
        let probes=[glow.at,glow.support(),normal.at,normal.support()];
        let before=probes.map(|p|app.world.get_light(p));
        let mut verts=Vec::new();app.ship_frame_vertices(&mut verts,None);
        assert!(verts.iter().any(|v|v.tile==crate::texture::TILE_GLOW_FRAME_BACK as u32));
        assert!(verts.iter().any(|v|v.tile==crate::texture::TILE_ITEM_FRAME_BACK as u32));
        let bright=verts.iter().filter(|v|v.position[0]<9.5).collect::<Vec<_>>();
        let dark=verts.iter().filter(|v|v.position[0]>9.5).collect::<Vec<_>>();
        assert!(!bright.is_empty()&&!dark.is_empty());
        assert!(bright.iter().any(|v|v.light==[1.,1.]));
        assert!(dark.iter().all(|v|v.light!=[1.,1.]));
        assert_eq!(before,probes.map(|p|app.world.get_light(p)));
        let bytes=save::world_to_bytes(&app.world);
        app.world=save::game_from_bytes(&bytes).unwrap().world;
        aim(&mut app,glow);
        assert!(app.attack_ship_frame(app.player.eye(),app.player.look_dir()));
        app.attack_cooldown=0.;
        assert!(app.attack_ship_frame(app.player.eye(),app.player.look_dir()));
        assert_eq!(app.drops.len(),2);
        assert_eq!(app.drops[0].stack.item,ITEM_STICK);
        assert_eq!(app.drops[1].stack.item,ITEM_GLOW_ITEM_FRAME);
        assert_ne!(app.drops[1].stack.item,ITEM_ITEM_FRAME);
        assert_eq!(app.world.item_frames().len(),1);
        println!("GLOW_FRAME_APP_OK placed=2 normal_dark=1 item_full_light=1 chunk_light_unchanged=1 reopened=1 drops=2");
    }
}

#[cfg(test)]
mod integrated_glow_damage_test {
    use super::*;
    use crate::{item::{ITEM_GLOW_ITEM_FRAME,ITEM_ITEM_FRAME,ITEM_STICK},item_frame::ItemFrame};
    #[test]
    fn explosao_remove_a_variante_luminosa_sem_duplicar_a_comum() {
        for creative in [false,true] {
            let mut app=App::build(AudioEngine::silent_for_test);
            app.world=World::new(24);
            let support=IVec3::new(8,160,8);
            app.world.set_block_quiet(support,crate::block::BEDROCK);
            let frame=ItemFrame::placed_variant(support+IVec3::new(0,0,1),IVec3::new(0,0,1),true).unwrap();
            assert!(app.world.place_item_frame(frame));
            assert!(app.world.insert_frame_item(frame,ItemStack::new(&app.items,ITEM_STICK,1),&app.items));
            let center=frame.center()+frame.normal();
            app.blast_item_frames(center,3.,creative);
            assert!(app.world.item_frames().is_empty());
            assert_eq!(app.world.get_block(support),crate::block::BEDROCK);
            assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_GLOW_ITEM_FRAME).count(),usize::from(!creative));
            assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_ITEM_FRAME).count(),0);
            assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_STICK).count(),usize::from(!creative));
            app.blast_item_frames(center,3.,creative);
            assert_eq!(app.drops.len(),if creative{0}else{2});
        }
        println!("GENERAL_GLOW_DAMAGE_OK survival=2 creative=0 normal_duplicate=0");
    }
}

#[cfg(test)]
mod effect_overlay_app_test {
    use super::*;
    use crate::{item::{ITEM_PUFFERFISH,ITEM_MILK_BUCKET,ITEM_BUCKET},texpack::{HudSprites,HudSpriteMesh,SpriteRect}};
    #[test]
    fn efeitos_overlay_recebe_comida_real_e_leite() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(9);
        app.goto(ShellScreen::Playing);
        app.grabbed=true;app.ui_open=false;
        app.player.pos=Vec3::new(0.5,150.,0.5);
        app.player.pitch=0.9;app.survival.mode=GameMode::Survival;
        app.survival.hunger=10.;app.survival.saturation=0.;
        app.survival.inventory.selected=0;
        let mut sprites=HudSprites::default();
        for kind in [EffectKind::Poison,EffectKind::Hunger,EffectKind::Nausea] {
            sprites.effect_icons[kind.id() as usize]=Some(HudSpriteMesh{width:18,height:18,
                rects:vec![SpriteRect{xyxy:[0,0,18,18],color:[40,80,kind.id(),255]}]});
        }
        assert!(app.effect_overlay_cache.build(16./9.,&app.survival.effects,true,&sprites).is_empty());
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_PUFFERFISH,1));
        app.mouse_right=true;app.use_right(true);
        for _ in 0..crate::eating::EAT_TICKS {app.tick_eating(0.05);}
        app.mouse_right=false;app.tick_eating(0.05);
        assert_eq!(app.survival.effects.len(),3);
        let v=app.effect_overlay_cache.build(16./9.,&app.survival.effects,true,&sprites).to_vec();
        assert_eq!(v.len(),36);
        let mut inv=Vec::new();
        let layout=crate::hud::java_inventory_layout(1920,1080);
        crate::hud::effect_overlay::push_inventory_effects(&mut inv,layout.panel,16./9.,
            &app.survival.effects,(-2.,-2.),&sprites);
        assert!(!inv.is_empty());
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_MILK_BUCKET,1));
        app.mouse_right=true;app.use_right(true);
        for _ in 0..34 {app.drink_tick(0.05);}
        assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_BUCKET);
        assert!(app.survival.effects.is_empty());
        assert!(app.effect_overlay_cache.build(16./9.,&app.survival.effects,true,&sprites).is_empty());
        inv.clear();
        crate::hud::effect_overlay::push_inventory_effects(&mut inv,layout.panel,16./9.,
            &app.survival.effects,(-2.,-2.),&sprites);
        assert!(inv.is_empty());
        println!("EFFECT_OVERLAY_APP_OK food=1 icons=3 inventory=1 milk=1 empty=1");
    }
}

#[cfg(test)]
mod sign_app_tests{
    use super::*;
    use crate::{item::ITEM_OAK_SIGN,sign::SignPose};
    #[test]
    fn placa_coloca_edita_duas_faces_renderiza_e_cai_ao_perder_apoio(){
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(185);
        let support=IVec3::new(8,160,8);let at=support+IVec3::new(0,1,0);
        app.world.set_block_quiet(support,STONE);
        app.world.set_block_quiet(IVec3::new(8,160,10),STONE);
        app.survival.mode=GameMode::Survival;app.screen=ShellScreen::Playing;app.grabbed=true;
        app.player=Player::new(Vec3::new(8.5,161.,10.5));app.player.yaw=0.;
        let eye=app.player.eye();
        let tip=Vec3::new(8.5,161.,8.5)-eye;
        app.player.pitch=tip.y.atan2(-tip.z);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_OAK_SIGN,2));
        app.use_right(true);
        assert!(app.sign_edit.is_some());assert!(SignPose::from_id(app.world.get_block(at)).is_some());
        assert_eq!(app.survival.inventory.slots[0].unwrap().count,1);
        assert!(app.sign_key(KeyCode::KeyT,Some("Guardião")));
        assert!(app.sign_key(KeyCode::Enter,None));
        assert!(app.sign_key(KeyCode::KeyA,Some("Açude")));
        app.mouse_ndc=(0.,-0.68);app.ui_click(false);
        assert!(app.sign_edit.is_none());
        let pose=SignPose::from_id(app.world.get_block(at)).unwrap();
        let center=pose.center(at);
        let aim=|a:&mut App,side:usize|{
            let dir=pose.front()*if side==0{1.}else{-1.};
            let eye=center+dir*2.;
            a.player=Player::new(eye-Vec3::new(0.,1.62,0.));
            let d=center-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);
            a.player.pitch=d.y.atan2((d.x*d.x+d.z*d.z).sqrt());
            a.grabbed=true;
        };
        aim(&mut app,1);
        app.use_right(true);assert_eq!(app.sign_edit.as_ref().unwrap().side,1);
        app.sign_key(KeyCode::KeyC,Some("Costas"));
        app.sign_key(KeyCode::Escape,None);
        assert_eq!(app.world.sign_texts()[&at].sides[0][0],"Guardião");
        assert_eq!(app.world.sign_texts()[&at].sides[1][0],"Costas");
        aim(&mut app,0);
        let mut front=Vec::new();app.sign_vertices(&mut front,None);
        aim(&mut app,1);
        let mut back=Vec::new();app.sign_vertices(&mut back,None);
        assert!(!front.is_empty()&&!back.is_empty());assert_ne!(front.len(),back.len());
        assert_eq!(app.sign_cache.borrow().len(),1);
        let bytes=save::world_to_bytes(&app.world);
        app.world=save::game_from_bytes(&bytes).unwrap().world;
        assert_eq!(app.world.sign_texts()[&at].sides[0][1],"Açude");
        app.world.set_block(support,crate::block::AIR);
        app.prune_sign_support(Some(support));app.prune_sign_support(None);
        assert!(app.world.sign_texts().is_empty());assert!(app.world.get_block(at).is_air());
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_OAK_SIGN).count(),1);
        println!("SIGN_APP_OK placed=1 edits=2 front=1 back=1 cache=1 reopened=1 support_drop=1");
    }
}

#[cfg(test)]
mod dyed_wool_app_test {
    use super::*;
    use crate::dye_palette::DyeColor;
    #[test]
    fn la_tingida_coloca_quebra_e_reabre_sem_voltar_a_branca(){
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(44);
        let support=IVec3::new(8,150,8);
        for x in 7..=9{for z in 10..=12 {app.world.set_block_quiet(IVec3::new(x,148,z),STONE);}}
        app.world.set_block_quiet(support,STONE);
        app.player=Player::new(Vec3::new(8.5,149.,11.5));
        let aim=Vec3::new(8.5,150.5,8.5)-app.player.eye();
        app.player.yaw=(-aim.x).atan2(-aim.z);
        app.player.pitch=aim.y.atan2(aim.x.hypot(aim.z));
        app.survival.mode=GameMode::Survival;app.screen=ShellScreen::Playing;
        app.grabbed=true;app.ui_open=false;
        app.survival.inventory.selected=0;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,DyeColor::Red.wool(),2));
        app.use_right(true);
        let placed=IVec3::new(8,150,9);
        assert_eq!(app.world.get_block(placed),DyeColor::Red.block());
        assert_eq!(app.survival.inventory.held().unwrap().count,1);
        app.world=save::game_from_bytes(&save::world_to_bytes(&app.world)).unwrap().world;
        assert_eq!(app.world.get_block(placed),DyeColor::Red.block());
        app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,crate::item::ITEM_SHEARS,1));
        app.survival.inventory.selected=1;app.mouse_left=true;
        for _ in 0..80 {
            app.break_tick(0.05);
            if app.world.get_block(placed)==crate::block::AIR {break;}
        }
        assert_eq!(app.world.get_block(placed),crate::block::AIR);
        assert_eq!(app.world.get_block(support),STONE);
        app.mouse_left=false;app.break_tick(0.05);
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==DyeColor::Red.wool()).count(),1);
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_WOOL).count(),0);
        println!("DYE_WOOL_APP_OK placed=1 reopened=1 drop_red=1 white=0 support=1");
    }
}

#[cfg(test)]
mod bee_app_tests{
    use super::*;
    use crate::{bee::{HivePose,HONEY_MAX},item::{ITEM_HONEYCOMB,ITEM_HONEY_BOTTLE,ITEM_SHEARS}};
    #[test]
    fn abelhas_qa_app_colhe_favo_garrafa_e_cura_veneno(){
        let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(615);
        let p=IVec3::new(8,160,8);let id=HivePose{nest:false,facing:1,full:true}.id();
        app.world.set_block_quiet(p,id);
        app.world.set_block_quiet(p+IVec3::new(0,-2,0),crate::block::CAMPFIRE_LIT);
        assert!(app.world.bees.add_inside_qa(p));
        app.player=Player::new(Vec3::new(8.5,158.88,11.5));
        app.player.yaw=0.;app.player.pitch=0.;app.survival.mode=GameMode::Survival;
        app.screen=ShellScreen::Playing;app.grabbed=true;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_SHEARS,1));
        let durability=app.held_stack().unwrap().durability.unwrap();
        assert_eq!(raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).unwrap().block,p);
        app.use_right(true);app.use_right(true);
        assert_eq!(app.world.bees.hives[&p].honey,0);
        assert_eq!(app.held_stack().unwrap().durability,Some(durability-1));
        assert_eq!(app.drops.iter().map(|d|u32::from(d.stack.count)).sum::<u32>(),3);
        assert_eq!(app.drops[0].stack.item,ITEM_HONEYCOMB);
        let mut colony=std::mem::take(&mut app.world.bees);
        assert!(colony.set_level(&mut app.world,p,HONEY_MAX));app.world.bees=colony;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_GLASS_BOTTLE,1));
        app.use_right(true);assert_eq!(app.held_stack().unwrap().item,ITEM_HONEY_BOTTLE);
        app.survival.effects.apply(crate::alchemy::EffectKind::Poison,0,10.);
        app.survival.effects.apply(crate::alchemy::EffectKind::Regeneration,0,10.);
        app.survival.hunger=12.;app.use_right(true);app.mouse_right=true;
        for _ in 0..25{app.drink_tick(0.1);}
        assert_eq!(app.held_stack().unwrap().item,ITEM_GLASS_BOTTLE);
        assert_eq!(app.survival.hunger,18.);
        assert!(!app.survival.effects.has(crate::alchemy::EffectKind::Poison));
        assert!(app.survival.effects.has(crate::alchemy::EffectKind::Regeneration));
        let mut colony=std::mem::take(&mut app.world.bees);
        colony.set_level(&mut app.world,p,HONEY_MAX);
        app.world.set_block_quiet(p+IVec3::new(0,-1,0),STONE);
        assert_eq!(colony.harvest(&mut app.world,p),Some(false));app.world.bees=colony;
        let mut vertices=Vec::new();app.bee_vertices_qa(&mut vertices,None);
        assert!(!vertices.is_empty());assert!(vertices.iter().all(|v|v.tile==crate::mob_model::EntitySheet::BeeAngry.layer()as u32));
        let bytes=save::world_to_bytes(&app.world);let restored=save::game_from_bytes(&bytes).unwrap().world;
        assert_eq!(restored.bees,app.world.bees);
        println!("BEES_QA_APP_OK shears=1 comb=3 bottle=1 poison_only=1 duplicate=0 reopened=1");
    }
}

#[cfg(test)]
#[test]
fn abelhas_qa_app_feed_flower_uma_vez(){
    use crate::{bee::{HivePose,Phase},item::ITEM_FLOWER};
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(571);
    let p=IVec3::new(8,160,8);
    app.world.set_block_quiet(p,HivePose{nest:true,facing:1,full:false}.id());
    app.world.bees.add_inside_qa(p);app.world.bees.add_inside_qa(p);
    for (i,b) in app.world.bees.bees.iter_mut().enumerate(){b.phase=Phase::Seek;b.pos=Vec3::new(8.5+i as f32,160.5,10.5);}
    app.survival.mode=GameMode::Survival;app.screen=ShellScreen::Playing;app.grabbed=true;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_FLOWER,3));
    for x in [8.5,9.5]{
        app.player=Player::new(Vec3::new(x,158.88,13.5));app.player.yaw=0.;app.player.pitch=0.;
        app.use_right(true);app.use_right(true);
    }
    assert_eq!(app.held_stack().unwrap().count,1);
    assert_eq!(app.world.bees.ages.len(),2);
    let mut c=std::mem::take(&mut app.world.bees);
    for _ in 0..70{c.tick_qa(&mut app.world,true,true,None);}
    app.world.bees=c;
    assert_eq!(app.world.bees.bees.len(),3);assert!(app.world.bees.juvenile(2));
    let bytes=save::world_to_bytes(&app.world);let opened=save::game_from_bytes(&bytes).unwrap().world;
    assert_eq!(opened.bees,app.world.bees);
    println!("BEES_BREED_APP_OK fed=2 flowers_consumed=2 repeated=0 baby=1 reopened=1");
}

#[cfg(test)]
mod player_column_app_test {
    use super::*;
    use crate::biome::{biome_at,climate_at};

    #[test]
    fn player_column_cache_app_f3_and_weather_survive_teleport_seed_and_dimension() {
        let mut app=App::build(AudioEngine::silent_for_test);
        for (seed,x,z) in [(7,-1,-1),(7,16,16),(10972397103727567392,379,-231)] {
            app.base_seed=seed;
            app.world=World::new(seed);
            app.player.pos=Vec3::new(x as f32+0.5,235.,z as f32+0.5);
            app.weather.kind=crate::weather::WeatherKind::Rain;
            let direct=biome_at(seed,x,z);
            let c=climate_at(seed,x,z);
            let expected=format!("{} T{:.2} U{:.2}",direct.name(),c.temperature,c.humidity);
            let precip=match precipitation_at(app.weather.kind,direct) {
                Precipitation::Rain=>"CHOVENDO AQUI",
                Precipitation::Snow=>"NEVANDO AQUI",
                Precipitation::None=>"SECO AQUI (DESERTO)",
            };
            // Mesmo texto e clima de jogo em quadro repetido; nenhuma
            // dependência de resolução, textura, configuração ou câmera.
            for _ in 0..3 {
                let info=app.debug_info();
                assert_eq!(info.biome,expected);
                assert!(info.weather.contains(precip));
                assert_eq!(app.player_column.biome(seed,x,z),direct);
            }
        }
        // A dimensão não deve herdar a etiqueta do Overworld.
        app.world.dimension=Dimension::Final;
        let info=app.debug_info();
        assert_eq!(info.biome,"DIMENSAO FINAL");
        assert!(info.weather.is_empty());
        println!("PLAYER_COLUMN_APP_OK seeds=2 positions=3 frames=9 dimension=1");
    }
}

#[cfg(test)]
#[test]
#[ignore = "precisa do cenário Geral de abelhas preparado"]
fn geral_abelhas_coleta_e_cria_mesmo_save() {
    use std::{fs,path::PathBuf};
    use crate::{bee::Phase,item::{ITEM_HONEYCOMB,ITEM_HONEY_BOTTLE}};
    let root=PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_BEES_ROOT").unwrap());
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter()
        .find(|e|e.slug=="qa-abelhas-coleta-e-cria").unwrap();
    let original=fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());
    app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    assert_eq!(app.world.bees.bees.len(),2);
    assert_eq!(app.world.bees.hives.len(),3);
    let aim=|app:&mut App,to:Vec3,feet:Vec3|{
        app.player=Player::new(feet);
        let d=to-app.player.eye();
        app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    for (i,x) in [5,10].into_iter().enumerate(){
        app.survival.inventory.selected=i;
        aim(&mut app,Vec3::new(x as f32+0.5,145.5,5.5),Vec3::new(x as f32+0.5,143.,8.5));
        app.use_right(true);app.use_right(true);
        assert_eq!(app.world.bees.hives[&IVec3::new(x,145,5)].honey,0);
    }
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_HONEYCOMB).map(|d|u32::from(d.stack.count)).sum::<u32>(),3);
    assert_eq!(app.survival.inventory.count_item(ITEM_HONEY_BOTTLE),1);
    app.survival.inventory.selected=2;
    let positions:Vec<_>=app.world.bees.bees.iter().map(|b|b.pos).collect();
    for p in positions{
        aim(&mut app,p,Vec3::new(p.x,143.,11.));
        app.use_right(true);app.use_right(true);
    }
    assert_eq!(app.survival.inventory.slots[2].unwrap().count,6);
    assert_eq!(app.world.bees.ages.len(),2);
    let mut colony=std::mem::take(&mut app.world.bees);
    for _ in 0..80{colony.tick_qa(&mut app.world,true,true,None);}
    app.world.bees=colony;
    assert_eq!(app.world.bees.bees.len(),3);
    assert_eq!(app.world.bees.bees.iter().filter(|b|app.world.bees.juvenile(b.id)).count(),1);
    assert!(app.world.bees.bees.iter().any(|b|b.phase!=Phase::Inside));
    assert_eq!(fs::read(&entry.save_path).unwrap(),original);
    assert!(app.save_game());
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(app.world.bees.bees.len(),3);
    assert_eq!(app.world.bees.bees.iter().filter(|b|app.world.bees.juvenile(b.id)).count(),1);
    assert_eq!(app.survival.inventory.count_item(ITEM_HONEY_BOTTLE),1);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_HONEYCOMB).map(|d|u32::from(d.stack.count)).sum::<u32>(),3);
    println!("GENERAL_BEES_APP_OK full=2 comb=3 honey=1 fed=2 baby=1 reopen=1 before_save_unchanged=1");
}

#[cfg(test)]
mod sheep_color_app_tests {
    use super::*;
    use crate::{dye_palette::DyeColor as C, item::{ITEM_DIAMOND_SWORD, ITEM_SHEARS}};
    #[test]
    fn sheep_color_app_dye_shear_regrow_reopen_death() {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(94);
        let pos=Vec3::new(8.5,150.,8.5);
        for x in 5..=11 {for z in 5..=12 {app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);}}
        app.player=Player::new(Vec3::new(8.5,150.,11.1));
        let target=pos+Vec3::new(0.,0.8,0.)-app.player.eye();
        app.player.yaw=(-target.x).atan2(-target.z);
        app.player.pitch=target.y.atan2(target.x.hypot(target.z));
        app.screen=ShellScreen::Playing; app.grabbed=true;app.eco=None;app.ui_open=false;
        app.survival.mode=GameMode::Survival;
        app.mobs=vec![Mob::new(MobKind::Sheep,pos,37)];
        let white=app.mobs[0];
        let hive=IVec3::new(4,151,7);
        app.world.set_block_quiet(hive,crate::bee::HivePose{nest:true,facing:1,full:false}.id());
        assert!(app.world.bees.add_inside_qa(hive));
        let bee=&mut app.world.bees.bees[0];bee.phase=crate::bee::Phase::Seek;
        bee.pos=Vec3::new(4.5,151.5,9.5);let bee_id=bee.id;
        assert!(app.world.bees.feed_qa(bee_id,crate::item::ITEM_FLOWER));
        let colony=app.world.bees.clone();
        let sign_at=IVec3::new(13,150,8);
        let pose=crate::sign::SignPose::Standing(6);
        app.world.set_block_quiet(pose.support(sign_at),STONE);
        assert!(app.world.place_sign(sign_at,pose));
        assert!(app.world.set_sign_text(sign_at,pose.id(),0,["Curral".into(),"Água".into(),"".into(),"".into()]));
        let signs=app.world.sign_texts().clone();
        // The resident squid is far enough from the sheep/player interaction ray.
        let squid=Mob::new(MobKind::Squid,Vec3::new(12.5,145.,7.5),1001);
        app.world.set_block_quiet(squid.pos.block_pos(),crate::block::WATER);
        app.mobs.push(squid);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,C::Red.dye(),2));
        app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_SHEARS,1));
        app.survival.inventory.slots[2]=Some(ItemStack::new(&app.items,C::Blue.dye(),2));
        app.survival.inventory.slots[3]=Some(ItemStack::new(&app.items,ITEM_DIAMOND_SWORD,1));
        app.survival.inventory.selected=0;
        app.use_right(true);
        assert_eq!(app.mobs[0].wool_color(),C::Red);
        assert_eq!(app.survival.inventory.held().unwrap().count,1);
        app.use_right(true);
        assert_eq!(app.survival.inventory.held().unwrap().count,1);
        // Actual render vertex streams: only the existing fur vertices receive tint.
        let mut a=Vec::new();let mut b=Vec::new();
        app.mob_vertices(&mut a,&white);app.mob_vertices(&mut b,&app.mobs[0]);
        assert_eq!(a.len(),b.len());let mut fur=0;
        for (x,y) in a.iter().zip(&b){
            assert_eq!(x.tile,y.tile);assert_eq!(x.uv,y.uv);assert_eq!(x.light,y.light);
            // Idle pose may depend on the wall clock, so geometry comparison uses parts below.
            if x.tile==crate::mob_model::EntitySheet::SheepFur.layer() as u32 {
                fur+=1;assert_ne!(x.color,y.color);
            }else{assert_eq!(x.color,y.color);}
        }
        assert_eq!(fur,6*36);
        let p=crate::mob_model::MobModelParams::idle();
        assert_eq!(crate::mob_model::live_mob_parts(&white,&p),crate::mob_model::live_mob_parts(&app.mobs[0],&p));
        app.survival.inventory.selected=2;app.survival.mode=GameMode::Creative;
        app.use_right(true);assert_eq!(app.mobs[0].wool_color(),C::Blue);
        assert_eq!(app.survival.inventory.held().unwrap().count,2);
        app.survival.mode=GameMode::Survival;app.survival.inventory.selected=1;
        app.use_right(true);assert!(app.mobs[0].is_sheared());
        assert_eq!(app.drops.len(),1);let harvested=app.drops[0].stack;
        assert_eq!(harvested.item,C::Blue.wool());assert!((1..=3).contains(&harvested.count));
        app.use_right(true);assert_eq!(app.drops.len(),1);
        app.survival.inventory.selected=0;
        app.use_right(true);assert_eq!(app.mobs[0].wool_color(),C::Blue);
        assert_eq!(app.survival.inventory.held().unwrap().count,1);
        let dir=std::env::temp_dir().join(format!("techcraft-sheep-color-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
        app.current_world=Some(crate::shell::WorldEntry{name:"QA ovelhas".into(),slug:"qa-ovelhas".into(),dir:dir.clone(),
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        assert!(app.save_game());
        let disk=save::load_game(&path).unwrap();assert_eq!(disk.versao,58);
        assert_eq!(disk.world.bees,colony);assert_eq!(disk.world.sign_texts(),&signs);
        assert_eq!(disk.world.squid_records().len(),1);
        app.load_save_from(&path).unwrap();app.eco=None;
        assert_eq!(app.world.bees,colony);assert_eq!(app.world.sign_texts(),&signs);
        assert!(app.mobs.iter().any(|m|m.id==1001&&m.kind==MobKind::Squid));
        let index=app.mobs.iter().position(|m|m.id==37).unwrap();
        assert_eq!(app.mobs[index].wool_color(),C::Blue);assert!(app.mobs[index].is_sheared());
        // Replay real AI decisions on stationary grass until one requests grazing;
        // then apply the same world-edit path used by App::update.
        let mut grazed=false;
        for _ in 0..160{
            app.mobs[index].think_timer=0.;
            let result=crate::mobs::update_mobs(&mut app.mobs,&app.world,pos,true,0.,0.);
            if let Some(req)=result.wool_grazes.first(){
                let at=crate::shearing::apply_graze(&mut app.mobs,&mut app.world,*req).unwrap();
                assert_eq!(at,IVec3::new(8,149,8));grazed=true;break;
            }
        }
        assert!(grazed);assert!(!app.mobs[index].is_sheared());
        assert_eq!(app.mobs[index].wool_color(),C::Blue);
        assert!(app.save_game());app.load_save_from(&path).unwrap();
        assert_eq!(app.world.bees,colony);assert_eq!(app.world.sign_texts(),&signs);
        assert!(app.mobs.iter().any(|m|m.id==1001&&m.kind==MobKind::Squid));
        let index=app.mobs.iter().position(|m|m.id==37).unwrap();
        assert!(!app.mobs[index].is_sheared());assert_eq!(app.mobs[index].wool_color(),C::Blue);
        app.survival.inventory.selected=3;
        app.attack_cooldown=0.; app.mobs[index].health=1.;
        assert!(app.attack_tick());
        assert!(!app.mobs.iter().any(|m|m.id==37));
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==C::Blue.wool()).count(),2);
        assert!(!app.drops.iter().any(|d|d.stack.item==C::White.wool()));
        std::fs::remove_dir_all(dir).unwrap();
        println!("SHEEP_COLOR_APP_OK dyes=2 same=1 creative=1 shear=1 regrow=1 reopened=2 loot=1 fur_vertices=216");
        println!("GENERAL_SHEEP_MIXED_APP_OK sheep=1 bees=1 ages=1 signs=1 squid=1 reopens=2");
    }
}

#[cfg(test)]
#[test]
fn advancement_qa_app_dimensao_xp_uma_vez_e_mundo_comum_intacto(){
    use crate::{advancement::{Advancement,Catalog,QA_ADVANCEMENT_VERSION,split_qa_save},
        vanilla_data::TagBake,advancement_qa,save::PlayerSave};
    let root=std::env::temp_dir().join(format!("tc-advance-app-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA avanços",693,GameMode::Survival.name()).unwrap();
    let control=crate::shell::create_world_entry(&root.join("mundos"),"Controle",694,GameMode::Survival.name()).unwrap();
    let player=PlayerSave::new(Vec3::new(4.5,162.,4.5),0.,0.,Vec3::new(4.5,162.,4.5),SurvivalState::new());
    let mut w=World::new(693);w.set_block_quiet(IVec3::new(4,161,4),STONE);
    save::save_game(&w,&player,&Default::default(),&entry.save_path).unwrap();
    save::save_game(&World::new(694),&player,&Default::default(),&control.save_path).unwrap();
    advancement_qa::sign_new(&root,&entry.save_path).unwrap();
    let control_bytes=std::fs::read(&control.save_path).unwrap();
    let make_catalog=||{
        let tags=TagBake::default();
        let tick=Advancement::from_local("story/qa_tick",br#"{"criteria":{"tick":{"trigger":"minecraft:tick"}},"rewards":{"experience":7}}"#,&tags,|_|None).unwrap();
        let dimension=Advancement::from_local("nether/qa_enter",br#"{"criteria":{"enter":{"trigger":"minecraft:changed_dimension","conditions":{"from":"minecraft:overworld","to":"minecraft:the_nether"}}},"rewards":{"experience":3}}"#,&tags,|_|None).unwrap();
        let unsupported=Advancement::from_local("story/qa_unsupported",br#"{"criteria":{"tick":{"trigger":"minecraft:tick"}},"rewards":{"loot":["minecraft:chests/qa"]}}"#,&tags,|_|None).unwrap();
        Catalog::new(vec![tick,dimension,unsupported]).unwrap()
    };
    let mut app=App::build(AudioEngine::silent_for_test);
    app.advancement_scope=Some(root.clone());app.advancement_fixture=Some(make_catalog());
    app.current_world=Some(entry.clone());
    app.load_save_from(&entry.save_path).unwrap();
    app.screen=ShellScreen::Playing;app.grabbed=true;
    app.update(0.05);
    assert_eq!(app.survival.experience.total,7);
    app.update(0.05);assert_eq!(app.survival.experience.total,7);
    // Usa a rotina real de viagem e a troca de dimensão, não concede
    // um critério manualmente.
    app.travel_through_portal();
    assert_eq!(app.world.dimension,Dimension::Infernal);
    assert_eq!(app.survival.experience.total,10);
    assert!(app.save_game());
    let bytes=std::fs::read(&entry.save_path).unwrap();
    assert_eq!(save::save_version_of(&bytes),Some(QA_ADVANCEMENT_VERSION));
    assert!(save::game_from_bytes(&bytes).is_err());
    let(inner,progress)=split_qa_save(&bytes).unwrap();
    assert_eq!(progress.obtained.len(),2);
    assert_eq!(save::game_from_bytes(&inner).unwrap().player.unwrap().survival.experience.total,10);
    let mut reopened=App::build(AudioEngine::silent_for_test);
    reopened.advancement_scope=Some(root.clone());reopened.advancement_fixture=Some(make_catalog());
    reopened.current_world=Some(entry.clone());reopened.load_save_from(&entry.save_path).unwrap();
    assert_eq!(reopened.world.dimension,Dimension::Infernal);
    reopened.screen=ShellScreen::Playing;reopened.grabbed=true;reopened.update(0.05);
    assert_eq!(reopened.survival.experience.total,10);
    reopened.travel_through_portal();reopened.travel_through_portal();
    assert_eq!(reopened.survival.experience.total,10);
    assert!(reopened.save_game());
    let (_,after)=split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap();
    assert_eq!(after,progress);
    // Um save comum, mesmo no diretório de QA, sem sua própria
    // assinatura não herda progresso, XP ou envelope.
    reopened.current_world=Some(control.clone());reopened.load_save_from(&control.save_path).unwrap();
    assert!(reopened.advancement_session.is_none());
    reopened.screen=ShellScreen::Playing;reopened.grabbed=true;reopened.update(0.05);
    assert_eq!(reopened.survival.experience.total,0);
    assert_eq!(std::fs::read(&control.save_path).unwrap(),control_bytes);
    std::fs::remove_dir_all(root).unwrap();
    println!("ADVANCEMENT_APP_QA_OK events=2 xp=10 travel=3 reopens=2 duplicate=0 unsupported=1 normal_unchanged=1");
}

#[cfg(test)]
#[test]
fn advancement_qa_inventory_pickup_e_receita_nova_sem_duplicar(){
    use crate::{advancement::split_qa_save,advancement_qa,
        item::{ITEM_DIAMOND,ITEM_LOG},save::PlayerSave};
    let root=std::env::temp_dir().join(format!("tc-advance-inventory-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let reference=root.join("fixture");
    let recipe=reference.join("data/minecraft/recipe/qa_stick.json");
    let discover=reference.join("data/minecraft/advancement/recipes/qa_stick.json");
    let inv=reference.join("data/minecraft/advancement/story/qa_diamond.json");
    let unlocked=reference.join("data/minecraft/advancement/story/qa_unlocked.json");
    let multi=reference.join("data/minecraft/advancement/story/qa_multi.json");
    let empty=reference.join("data/minecraft/advancement/story/qa_empty.json");
    for p in [&recipe,&discover,&inv,&unlocked,&multi,&empty]{std::fs::create_dir_all(p.parent().unwrap()).unwrap();}
    std::fs::write(recipe,br#"{"type":"minecraft:crafting_shaped","pattern":["A","A"],"key":{"A":"minecraft:oak_planks"},"result":{"id":"minecraft:stick","count":4}}"#).unwrap();
    std::fs::write(discover,br#"{"criteria":{"log":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":"minecraft:oak_log"}]}}},"requirements":[["log"]],"rewards":{"recipes":["minecraft:qa_stick"]}}"#).unwrap();
    std::fs::write(inv,br#"{"criteria":{"found":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":"minecraft:diamond","count":{"min":2}}]}}},"rewards":{"experience":4}}"#).unwrap();
    std::fs::write(unlocked,br#"{"criteria":{"learned":{"trigger":"minecraft:recipe_unlocked","conditions":{"recipe":"minecraft:qa_stick"}}},"rewards":{"experience":2}}"#).unwrap();
    std::fs::write(multi,br#"{"criteria":{"both":{"trigger":"minecraft:inventory_changed","conditions":{"slots":{"occupied":2,"empty":39},"items":[{"items":"minecraft:diamond"},{"items":"minecraft:oak_log"}]}}}}"#).unwrap();
    std::fs::write(empty,br#"{"criteria":{"clear":{"trigger":"minecraft:inventory_changed","conditions":{"slots":{"occupied":0,"empty":41}}}}}"#).unwrap();
    let data=crate::vanilla_data::load_from_path(&reference).unwrap();
    assert_eq!(data.advancements.entries.len(),4);
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA avanços inventário",694,GameMode::Survival.name()).unwrap();
    let pos=Vec3::new(4.5,162.,4.5);
    let mut w=World::new(694);w.set_block_quiet(IVec3::new(4,161,4),STONE);
    save::save_game(&w,&PlayerSave::new(pos,0.,0.,pos,SurvivalState::new()),&Default::default(),&entry.save_path).unwrap();
    advancement_qa::sign_new(&root,&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.advancement_scope=Some(root.clone());app.current_world=Some(entry.clone());
    app.load_save_from(&entry.save_path).unwrap();
    app.advancement_fixture=Some(data.advancements); // moved only after recipe bake
    // Catalog and recipe rules are from the same local fixture; reload
    // because only advancement ownership was moved into the test App.
    let recipes=crate::vanilla_data::load_from_path(&reference).unwrap();
    app.recipes=recipes.recipes.clone();
    app.recipe_discovery=crate::vanilla_data::recipe_discovery::DiscoverySession::new(Some(&recipes),&app.recipes,Default::default());
    app.screen=ShellScreen::Playing;app.grabbed=true;
    for (item,count) in [(ITEM_DIAMOND,2),(ITEM_LOG,1)]{
        let mut drop=crate::drops::DroppedItem::new(ItemStack::new(&app.items,item,count),pos,Vec3::ZERO);
        drop.pickup_delay=0.;
        app.drops.push(drop);
    }
    for _ in 0..4{app.update(0.05);}
    assert_eq!(app.survival.inventory.count_item(ITEM_DIAMOND),2);
    assert_eq!(app.survival.inventory.count_item(ITEM_LOG),1);
    assert_eq!(app.survival.experience.total,6);
    assert!(app.recipe_discovery.archived().known.contains("minecraft:qa_stick"));
    assert!(app.save_game());
    let (inner,progress)=split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap();
    assert_eq!(progress.obtained.len(),3);
    assert!(progress.obtained.contains_key("minecraft:story/qa_multi"));
    assert!(save::game_from_bytes(&inner).unwrap().recipe_discovery.known.contains("minecraft:qa_stick"));
    let mut reopened=App::build(AudioEngine::silent_for_test);
    reopened.advancement_scope=Some(root.clone());reopened.current_world=Some(entry.clone());
    reopened.load_save_from(&entry.save_path).unwrap();
    reopened.advancement_fixture=app.advancement_fixture.take();
    reopened.screen=ShellScreen::Playing;reopened.grabbed=true;
    for _ in 0..4{reopened.update(0.05);}
    assert_eq!(reopened.survival.experience.total,6);
    assert!(reopened.save_game());
    assert_eq!(split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap().1,progress);
    // Retirar as duas pilhas passa por uma mudança de slot vazio, não
    // pode exigir a presença de uma pilha "fantasma" para disparar.
    for item in [ITEM_DIAMOND,ITEM_LOG]{
        let slot=reopened.survival.inventory.slots[..crate::item::HOTBAR_SLOTS].iter()
            .position(|s|s.is_some_and(|s|s.item==item)).unwrap();
        reopened.survival.inventory.set_selected(slot);
        reopened.drop_selected(true);
    }
    assert_eq!(reopened.drops.len(),2);
    assert!(reopened.save_game()); // flush antes de serializar
    let (_,cleared)=split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap();
    assert_eq!(cleared.obtained.len(),4);
    assert!(cleared.obtained.contains_key("minecraft:story/qa_empty"));
    assert_eq!(reopened.survival.experience.total,6);
    std::fs::remove_dir_all(root).unwrap();
    println!("ADVANCEMENT_INVENTORY_APP_QA_OK pickups=2 recipe=1 xp=6 reopens=2 duplicate=0");
    println!("ADVANCEMENT_INVENTORY_SLOTS_APP_OK multi=1 clear=1 persisted=4 no_extra_xp=1");
}

#[cfg(test)]
#[test]
fn advancement_qa_consumption_sleep_real_finish_only(){
    use crate::{advancement::{Advancement,Catalog,split_qa_save},advancement_qa,
        vanilla_data::TagBake,save::PlayerSave,item::{ITEM_APPLE,ITEM_MILK_BUCKET,ITEM_HONEY_BOTTLE,ITEM_WATER_BOTTLE,ITEM_BUCKET,ITEM_GLASS_BOTTLE}};
    let root=std::env::temp_dir().join(format!("tc-advance-use-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA avanços uso",695,GameMode::Survival.name()).unwrap();
    let pos=Vec3::new(7.5,161.,8.5);let mut world=World::new(695);
    for x in 5..=10 {for z in 6..=11{world.set_block_quiet(IVec3::new(x,160,z),STONE);}}
    let bed=IVec3::new(8,161,8);assert!(place_bed(&mut world,bed,0));
    let mut state=SurvivalState::new();state.hunger=10.;
    let reg=ItemRegistry::new();
    for (i,(item,count)) in [(ITEM_APPLE,2),(ITEM_MILK_BUCKET,1),(ITEM_HONEY_BOTTLE,1),(ITEM_WATER_BOTTLE,1)].into_iter().enumerate(){
        state.inventory.slots[i]=Some(ItemStack::new(&reg,item,count));
    }
    save::save_game(&world,&PlayerSave::new(pos,0.,0.,pos,state),&Default::default(),&entry.save_path).unwrap();
    advancement_qa::sign_new(&root,&entry.save_path).unwrap();
    let tags=TagBake::default();let resolve=|name:&str|match name{
        "minecraft:apple"=>Some(ITEM_APPLE),"minecraft:milk_bucket"=>Some(ITEM_MILK_BUCKET),
        "minecraft:honey_bottle"=>Some(ITEM_HONEY_BOTTLE),"minecraft:potion"=>Some(ITEM_WATER_BOTTLE),_=>None};
    let mut entries=Vec::new();
    for (i,name) in ["apple","milk_bucket","honey_bottle","potion"].into_iter().enumerate(){
        let data=r#"{"criteria":{"done":{"trigger":"minecraft:consume_item","conditions":{"item":{"items":"minecraft:FOOD"}}}},"rewards":{"experience":XP}}"#
            .replace("FOOD",name).replace("XP",&(i+1).to_string());
        entries.push(Advancement::from_local(&format!("story/{name}"),data.as_bytes(),&tags,resolve).unwrap());
    }
    entries.push(Advancement::from_local("story/any",br#"{"criteria":{"done":{"trigger":"minecraft:consume_item"}}}"#,&tags,resolve).unwrap());
    entries.push(Advancement::from_local("story/bed",br#"{"criteria":{"done":{"trigger":"minecraft:slept_in_bed"}},"rewards":{"experience":5}}"#,&tags,resolve).unwrap());
    entries.push(Advancement::from_local("story/unsupported",br#"{"criteria":{"done":{"trigger":"minecraft:consume_item","conditions":{"item":{"items":"minecraft:apple","components":{"minecraft:custom_name":"x"}}}}}}"#,&tags,resolve).unwrap());
    let mut app=App::build(AudioEngine::silent_for_test);app.advancement_scope=Some(root.clone());app.current_world=Some(entry.clone());
    app.load_save_from(&entry.save_path).unwrap();app.advancement_fixture=Some(Catalog::new(entries).unwrap());
    app.screen=ShellScreen::Playing;app.grabbed=true;
    // Olha para o céu para não ativar a cama/ferramenta em vez de comer.
    app.player.pitch=1.2;app.mouse_right=true;app.use_right(true);
    assert!(app.eating.is_active());
    for _ in 0..12{app.tick_eating(0.05);}
    app.mouse_right=false;app.tick_eating(0.05);
    assert_eq!(app.survival.experience.total,0);assert_eq!(app.held_stack().unwrap().count,2);
    app.mouse_right=true;app.use_right(true);
    for _ in 0..crate::eating::EAT_TICKS{app.tick_eating(0.05);}
    app.mouse_right=false;app.tick_eating(0.05);
    assert_eq!(app.survival.experience.total,1);assert_eq!(app.held_stack().unwrap().count,1);
    for (slot,xp,returned) in [(1,3,ITEM_BUCKET),(2,6,ITEM_GLASS_BOTTLE),(3,10,ITEM_GLASS_BOTTLE)]{
        app.survival.inventory.set_selected(slot);
        app.mouse_right=true;app.use_right(true);assert!(app.drink.is_some());
        for _ in 0..12{app.drink_tick(0.05);}
        app.mouse_right=false;app.drink_tick(0.05);assert!(app.drink.is_none());
        assert_ne!(app.held_stack().unwrap().item,returned);
        app.mouse_right=true;app.use_right(true);
        for _ in 0..44{app.drink_tick(0.05);}
        app.mouse_right=false;app.drink_tick(0.05);
        assert_eq!(app.survival.experience.total,xp);assert_eq!(app.held_stack().unwrap().item,returned);
    }
    app.day.time_of_day=0.25;app.try_sleep_in_bed(bed);assert_eq!(app.survival.experience.total,10);
    app.day.time_of_day=0.75;app.mobs.push(crate::mobs::Mob::new(crate::mobs::MobKind::Zombie,app.player.pos,8));
    app.try_sleep_in_bed(bed);assert_eq!(app.survival.experience.total,10);app.mobs.clear();
    app.try_sleep_in_bed(bed);assert_eq!(app.survival.experience.total,15);
    assert!(app.save_game());
    let (_,progress)=split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap();
    assert_eq!(progress.obtained.len(),6);assert!(!progress.obtained.contains_key("minecraft:story/unsupported"));
    let mut reopen=App::build(AudioEngine::silent_for_test);reopen.advancement_scope=Some(root.clone());reopen.current_world=Some(entry.clone());
    reopen.load_save_from(&entry.save_path).unwrap();reopen.advancement_fixture=app.advancement_fixture.take();
    reopen.day.time_of_day=0.75;reopen.try_sleep_in_bed(bed);assert_eq!(reopen.survival.experience.total,15);
    assert!(reopen.save_game());assert_eq!(split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap().1,progress);
    std::fs::remove_dir_all(root).unwrap();
    println!("ADVANCEMENT_CONSUME_SLEEP_APP_OK food=1 drinks=3 canceled=4 sleep=1 refused_sleep=2 xp=15 reopens=2 duplicate=0");
}

#[cfg(test)]
#[test]
fn advancement_qa_craft_actual_recipe_keys_not_output(){
    use crate::{advancement::split_qa_save,advancement_qa,save::PlayerSave,
        item::{ItemId,ITEM_STICK,ITEM_PLANKS,ITEM_LOG,ITEM_TORCH,ITEM_STONE}};
    let root=std::env::temp_dir().join(format!("tc-advance-craft-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let reference=root.join("fixture");let recipe_dir=reference.join("data/minecraft/recipe");
    let advancement_dir=reference.join("data/minecraft/advancement/story");
    std::fs::create_dir_all(&recipe_dir).unwrap();std::fs::create_dir_all(&advancement_dir).unwrap();
    let vertical=br#"{"type":"minecraft:crafting_shaped","pattern":["P","P"],"key":{"P":"minecraft:oak_planks"},"result":{"id":"minecraft:stick","count":4}}"#;
    let horizontal=br#"{"type":"minecraft:crafting_shaped","pattern":["PP"],"key":{"P":"minecraft:oak_planks"},"result":{"id":"minecraft:stick","count":4}}"#;
    let logs=br#"{"type":"minecraft:crafting_shapeless","ingredients":["minecraft:oak_log"],"result":{"id":"minecraft:oak_planks","count":4}}"#;
    let ambiguous=br#"{"type":"minecraft:crafting_shapeless","ingredients":["minecraft:stick"],"result":{"id":"minecraft:torch","count":1}}"#;
    for (i,(name,bytes)) in [("qa_vertical",vertical.as_slice()),("qa_horizontal",horizontal.as_slice()),("qa_logs",logs.as_slice()),
        ("qa_ambig_a",ambiguous.as_slice()),("qa_ambig_b",ambiguous.as_slice())].into_iter().enumerate(){
        std::fs::write(recipe_dir.join(format!("{name}.json")),bytes).unwrap();
        let rule=r#"{"criteria":{"crafted":{"trigger":"minecraft:recipe_crafted","conditions":{"recipe_id":"minecraft:RECIPE"}}},"rewards":{"experience":XP}}"#
            .replace("RECIPE",name).replace("XP",&(i+1).to_string());
        std::fs::write(advancement_dir.join(format!("{name}.json")),rule).unwrap();
    }
    let mut data=crate::vanilla_data::load_from_path(&reference).unwrap();
    assert_eq!(data.advancements.entries.len(),5);
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA receitas feitas",696,GameMode::Survival.name()).unwrap();
    let pos=Vec3::new(4.5,162.,4.5);let mut world=World::new(696);world.set_block_quiet(IVec3::new(4,161,4),STONE);
    save::save_game(&world,&PlayerSave::new(pos,0.,0.,pos,SurvivalState::new()),&Default::default(),&entry.save_path).unwrap();
    advancement_qa::sign_new(&root,&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.advancement_scope=Some(root.clone());app.current_world=Some(entry.clone());
    app.load_save_from(&entry.save_path).unwrap();app.recipes=data.recipes.clone();
    app.advancement_fixture=Some(std::mem::take(&mut data.advancements));app.advancement_recipe_fixture=Some(data);
    app.screen=ShellScreen::Playing;app.open_ui(2,2);
    let base=crate::hud::java_inventory_layout(1280,720);
    let point=|r:crate::hud::Rect|((r.0+r.2)*0.5,(r.1+r.3)*0.5);
    let click=|a:&mut App,right:bool|{
        let layout=a.recipe_book_geometry(&base).map(|(inv,_)|inv).unwrap_or(base.clone());
        a.mouse_ndc=point(layout.output);a.personal_inventory_screen_click(&base,right);
    };
    let stock=|a:&mut App,slots:&[(usize,ItemId,u8)]|{
        for &(i,id,count) in slots{a.craft_grid.cells[i]=Some(ItemStack::new(&a.items,id,count));}
    };
    stock(&mut app,&[(0,ITEM_PLANKS,1),(2,ITEM_PLANKS,1)]);
    assert_eq!(app.craft_grid.preview(&app.recipes,&app.items).unwrap().item,ITEM_STICK);
    app.cursor_stack=Some(ItemStack::new(&app.items,ITEM_STONE,64));click(&mut app,false);
    assert_eq!(app.survival.experience.total,0);assert_eq!(app.craft_grid.cells.iter().flatten().count(),2);
    app.cursor_stack=None;click(&mut app,false);assert_eq!(app.survival.experience.total,1);
    assert_eq!(app.cursor_stack.unwrap().count,4);app.close_ui();app.open_ui(2,2);
    stock(&mut app,&[(0,ITEM_PLANKS,1),(1,ITEM_PLANKS,1)]);click(&mut app,true);
    assert_eq!(app.survival.inventory.count_item(ITEM_STICK),8);assert_eq!(app.survival.experience.total,3);
    stock(&mut app,&[(0,ITEM_LOG,2)]);app.keys.insert(KeyCode::ShiftLeft);click(&mut app,false);app.keys.remove(&KeyCode::ShiftLeft);
    assert_eq!(app.survival.inventory.count_item(ITEM_PLANKS),8);assert_eq!(app.survival.experience.total,6);
    stock(&mut app,&[(0,ITEM_STICK,1)]);click(&mut app,true);
    assert_eq!(app.survival.inventory.count_item(ITEM_TORCH),1);assert_eq!(app.survival.experience.total,6);
    app.close_ui();assert!(app.save_game());
    let (_,progress)=split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap();assert_eq!(progress.obtained.len(),3);
    let mut reopen=App::build(AudioEngine::silent_for_test);reopen.advancement_scope=Some(root.clone());reopen.current_world=Some(entry.clone());
    reopen.load_save_from(&entry.save_path).unwrap();reopen.advancement_fixture=app.advancement_fixture.take();
    reopen.advancement_recipe_fixture=app.advancement_recipe_fixture.take();
    reopen.recipes=reopen.advancement_recipe_fixture.as_ref().unwrap().recipes.clone();
    reopen.screen=ShellScreen::Playing;reopen.open_ui(2,2);
    stock(&mut reopen,&[(0,ITEM_PLANKS,1),(2,ITEM_PLANKS,1)]);click(&mut reopen,false);assert_eq!(reopen.survival.experience.total,6);
    reopen.close_ui();assert!(reopen.save_game());
    assert_eq!(split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap().1,progress);
    std::fs::remove_dir_all(root).unwrap();
    println!("ADVANCEMENT_RECIPE_CRAFTED_APP_OK keys=3 same_output=2 batches=2 blocked=1 ambiguous=2 xp=6 reopens=2 duplicate=0");
}

#[cfg(test)]
#[test]
fn advancement_screen_app_signed_only_pause_and_keys(){
    use crate::{advancement::{Advancement,Catalog},advancement_qa,save::PlayerSave,vanilla_data::TagBake};
    let mut app=App::build(AudioEngine::silent_for_test);
    app.screen=ShellScreen::Playing;app.grabbed=true;
    assert!(!app.advancement_screen_key(KeyCode::KeyL,ElementState::Pressed,false));
    assert!(!app.ui_open);
    let root=std::env::temp_dir().join(format!("tc-advance-screen-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA árvore de avanços",697,GameMode::Survival.name()).unwrap();
    let pos=Vec3::new(4.5,162.,4.5);let mut world=World::new(697);world.set_block_quiet(IVec3::new(4,161,4),STONE);
    let mut player=SurvivalState::new();
    player.inventory.slots[0]=Some(ItemStack::new(&app.items,crate::item::ITEM_STICK,3));
    save::save_game(&world,&PlayerSave::new(pos,0.,0.,pos,player),&Default::default(),&entry.save_path).unwrap();
    advancement_qa::sign_new(&root,&entry.save_path).unwrap();
    app.advancement_scope=Some(root.clone());app.current_world=Some(entry.clone());app.load_save_from(&entry.save_path).unwrap();
    let a=Advancement::from_local("story/root",br#"{"display":{"title":{"translate":"advancements.qa.title"}},"criteria":{"done":{"trigger":"minecraft:tick"}}}"#,&TagBake::default(),|_|None).unwrap();
    app.advancement_fixture=Some(Catalog::new(vec![a]).unwrap());
    app.screen=ShellScreen::Playing;app.grabbed=true;app.update(0.05);
    assert!(app.advancement_session.as_ref().unwrap().progress.obtained.contains_key("minecraft:story/root"));
    assert!(app.advancement_screen_key(KeyCode::KeyL,ElementState::Pressed,false));
    assert!(app.ui_open&&!app.grabbed&&app.advancement_screen.is_some());
    let day=app.day.time_of_day;let health=app.survival.health;let stack=app.held_stack().unwrap();
    for _ in 0..20{app.update(0.05);}
    assert_eq!(day,app.day.time_of_day);assert_eq!(health,app.survival.health);
    assert!(app.advancement_screen_key(KeyCode::KeyQ,ElementState::Pressed,false));
    assert_eq!(app.held_stack(),Some(stack));assert!(app.drops.is_empty());
    assert!(app.advancement_screen_key(KeyCode::KeyL,ElementState::Pressed,true));assert!(app.ui_open);
    assert!(app.advancement_screen_key(KeyCode::Escape,ElementState::Pressed,false));
    assert!(!app.ui_open&&app.advancement_screen.is_none()&&app.grabbed);
    assert!(app.save_game());
    std::fs::remove_dir_all(root).unwrap();
    println!("ADVANCEMENT_SCREEN_APP_OK signed=1 ordinary_refused=1 pause=1 q_refused=1 repeat=1 close=1 saved=1");
}

#[cfg(test)]
#[test]
#[ignore="requer cópia descartável da cena Geral18 de avanços"]
fn advancement_prepared_scene_pickup_food_l_reopen(){
    use crate::{advancement::{Advancement,Catalog,split_qa_save},vanilla_data::TagBake,
        item::{ITEM_CRAFTING_TABLE,ITEM_BREAD}};
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL18_ROOT").unwrap());
    let entries=crate::shell::list_worlds(&root.join("mundos"));
    let entry=entries.iter().find(|e|e.slug=="qa-avancos").unwrap().clone();
    let control=entries.iter().find(|e|e.slug!="qa-avancos").map(|e|(e.save_path.clone(),std::fs::read(&e.save_path).unwrap()));
    let original=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.advancement_scope=Some(root.clone());
    app.current_world=Some(entry.clone());app.load_save_from(&entry.save_path).unwrap();
    app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;
    let resolve=|id:&str|match id{"minecraft:crafting_table"=>Some(ITEM_CRAFTING_TABLE),"minecraft:bread"=>Some(ITEM_BREAD),_=>None};
    let tags=TagBake::default();
    let a=Advancement::from_local("story/root",br#"{"display":{"title":{"translate":"advancements.qa.story"}},"criteria":{"done":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":"minecraft:crafting_table"}]}}}}"#,&tags,resolve).unwrap();
    let b=Advancement::from_local("husbandry/root",br#"{"display":{"title":{"translate":"advancements.qa.husbandry"}},"criteria":{"done":{"trigger":"minecraft:consume_item","conditions":{"item":{"items":"minecraft:bread"}}}}}"#,&tags,resolve).unwrap();
    app.advancement_fixture=Some(Catalog::new(vec![a,b]).unwrap());
    for _ in 0..45{app.update(0.05);}
    assert_eq!(app.survival.inventory.count_item(ITEM_CRAFTING_TABLE),1);
    assert_eq!(app.survival.inventory.count_item(ITEM_BREAD),2);
    assert!(app.advancement_session.as_ref().unwrap().progress.obtained.contains_key("minecraft:story/root"));
    let slot=app.survival.inventory.slots[..crate::item::HOTBAR_SLOTS].iter().position(|s|s.is_some_and(|s|s.item==ITEM_BREAD)).unwrap();
    app.survival.inventory.set_selected(slot);app.player.pitch=1.2;app.mouse_right=true;app.use_right(true);
    for _ in 0..crate::eating::EAT_TICKS{app.tick_eating(0.05);}
    app.mouse_right=false;app.tick_eating(0.05);
    assert_eq!(app.survival.inventory.count_item(ITEM_BREAD),1);
    assert_eq!(app.advancement_session.as_ref().unwrap().progress.obtained.len(),2);
    assert!(app.advancement_screen_key(KeyCode::KeyL,ElementState::Pressed,false));
    assert_eq!(app.advancement_screen.as_ref().unwrap().tab_count(),2);
    assert!(app.advancement_screen_key(KeyCode::Escape,ElementState::Pressed,false));
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
    assert!(app.save_game());
    let (_,progress)=split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap();assert_eq!(progress.obtained.len(),2);
    let mut reopen=App::build(AudioEngine::silent_for_test);
    reopen.advancement_scope=Some(root);reopen.current_world=Some(entry.clone());reopen.load_save_from(&entry.save_path).unwrap();
    assert_eq!(reopen.advancement_session.as_ref().unwrap().progress,progress);
    assert_eq!(reopen.survival.inventory.count_item(ITEM_BREAD),1);
    if let Some((path,bytes))=control{assert_eq!(std::fs::read(path).unwrap(),bytes);}
    println!("GENERAL18_ADVANCEMENT_SCENE_OK pickup=1 food=1 tabs=2 key_l=1 reopen=1 source_before_save=1");
}

#[cfg(test)]
#[test]
fn advancement_enchant_app_real_button_and_save(){
    use crate::{advancement::{Advancement,Catalog,split_qa_save},advancement_qa,save::PlayerSave,vanilla_data::TagBake,
        item::{ITEM_IRON_PICKAXE,ITEM_BOOK,ITEM_ENCHANTED_BOOK,ITEM_LAPIS}};
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let temp=std::env::temp_dir().join(format!("tc-adv-enchant-{}-{nonce}",std::process::id()));std::fs::create_dir(&temp).unwrap();
    let table=IVec3::new(8,81,8);let pos=Vec3::new(8.5,80.,11.5);let tags=TagBake::default();
    let resolve=|id:&str|match id{"minecraft:iron_pickaxe"=>Some(ITEM_IRON_PICKAXE),"minecraft:book"=>Some(ITEM_BOOK),"minecraft:enchanted_book"=>Some(ITEM_ENCHANTED_BOOK),_=>None};
    for (i,input,outcome,key) in [(0,ITEM_IRON_PICKAXE,ITEM_IRON_PICKAXE,"iron_pickaxe"),(1,ITEM_BOOK,ITEM_ENCHANTED_BOOK,"enchanted_book")]{
        let root=temp.join(format!("world-{i}"));std::fs::create_dir(&root).unwrap();
        let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA mesa avanço",42,GameMode::Survival.name()).unwrap();
        let mut world=World::new(42);world.set_block_quiet(table,ENCHANTING_TABLE);world.set_block_quiet(IVec3::new(8,79,11),STONE);
        let mut survival=SurvivalState::new();let items=ItemRegistry::new();
        survival.inventory.slots[0]=Some(ItemStack::new(&items,input,1));survival.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_LAPIS,4));
        survival.enchant_seed=u32::MAX as u64;survival.experience.add(55);
        save::save_game(&world,&PlayerSave::new(pos,0.,0.,pos,survival),&Default::default(),&entry.save_path).unwrap();advancement_qa::sign_new(&root,&entry.save_path).unwrap();
        let mut rules=Vec::new();
        let outcome_condition=format!(r#"{{"levels":3,"item":{{"items":"minecraft:{key}"}}}}"#);
        for (name,conditions) in [("any","{}"),("cost",outcome_condition.as_str()),("requirement",r#"{"levels":6}"#),("before",r#"{"item":{"items":"minecraft:book"}}"#)]{
            let data=format!(r#"{{"criteria":{{"done":{{"trigger":"minecraft:enchanted_item","conditions":{conditions}}}}},"rewards":{{"experience":1}}}}"#);
            rules.push(Advancement::from_local(&format!("story/{name}"),data.as_bytes(),&tags,resolve).unwrap());
        }
        let mut app=App::build(AudioEngine::silent_for_test);app.advancement_scope=Some(root.clone());app.current_world=Some(entry.clone());app.load_save_from(&entry.save_path).unwrap();
        app.advancement_fixture=Some(Catalog::new(rules).unwrap());app.screen=ShellScreen::Playing;app.use_right(true);assert_eq!(app.enchant_open,Some(table));
        let layout=crate::hud::java_enchant_layout(1280,720);
        let press=|a:&mut App,r:crate::hud::Rect|{a.mouse_ndc=((r.0+r.2)*0.5,(r.1+r.3)*0.5);a.enchant_click_at(table,&layout,false);};
        press(&mut app,layout.inventory[0]);press(&mut app,layout.item);press(&mut app,layout.inventory[1]);press(&mut app,layout.lapis);
        let item=app.enchanting[&table].item.unwrap();assert_eq!(item.item,input);
        let views=app.enchant_option_views(table,app.enchanting[&table]).0;let third=views[2].as_ref().unwrap();assert_eq!((third.requirement,third.cost,third.affordable),(6,3,false));
        press(&mut app,layout.options[2]);assert_eq!(app.enchanting[&table].item,Some(item));assert!(app.advancement_session.as_ref().unwrap().progress.obtained.is_empty());
        app.survival.experience.add(17);press(&mut app,layout.options[2]);
        let result=app.enchanting[&table].item.unwrap();assert_eq!(result.item,outcome);assert!(!result.enchants.is_empty());
        assert_eq!(app.enchanting[&table].lapis.unwrap().count,1);assert_eq!(app.survival.experience.level,3);assert_eq!(app.survival.experience.points,2);
        let progress=app.advancement_session.as_ref().unwrap().progress.clone();assert_eq!(progress.obtained.keys().map(|s|s.as_str()).collect::<Vec<_>>(),["minecraft:story/any","minecraft:story/cost"]);
        let xp=app.survival.experience;press(&mut app,layout.options[2]);assert_eq!(app.survival.experience,xp);assert_eq!(app.advancement_session.as_ref().unwrap().progress,progress);
        app.close_ui();assert!(app.save_game());assert_eq!(split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap().1,progress);
        let mut reopen=App::build(AudioEngine::silent_for_test);reopen.advancement_scope=Some(root);reopen.current_world=Some(entry.clone());reopen.load_save_from(&entry.save_path).unwrap();
        assert_eq!(reopen.survival.experience,xp);assert_eq!(reopen.advancement_session.as_ref().unwrap().progress,progress);assert!(reopen.survival.inventory.slots.contains(&Some(result)));
    }
    std::fs::remove_dir_all(temp).unwrap();println!("ADVANCEMENT_ENCHANT_APP_OK actions=2 book_converted=1 displayed=6 cost=3 denied=2 repeat=0 xp_reward_each=2 reopened=2");
}

#[cfg(test)]
#[test]
fn advancement_fishing_app_real_bite_full_inventory_and_save(){
    use crate::block::WATER;
    use crate::{advancement::{Advancement,Catalog,split_qa_save},advancement_qa,save::PlayerSave,vanilla_data::TagBake,fishing::{Phase,Fishing,MAX_WAIT},
        item::{ITEM_FISHING_ROD,ITEM_COD,ITEM_SALMON,ITEM_PUFFERFISH,ITEM_TROPICAL_FISH,ITEM_STONE}};
    let tags=TagBake::default();let resolve=|s:&str|match s{"minecraft:cod"=>Some(ITEM_COD),"minecraft:salmon"=>Some(ITEM_SALMON),"minecraft:pufferfish"=>Some(ITEM_PUFFERFISH),"minecraft:tropical_fish"=>Some(ITEM_TROPICAL_FISH),_=>None};
    let criterion=br#"{"criteria":{"done":{"trigger":"minecraft:fishing_rod_hooked","conditions":{"item":{"items":["minecraft:cod","minecraft:salmon","minecraft:pufferfish","minecraft:tropical_fish"]}}}},"rewards":{"experience":2}}"#;
    let a=Advancement::from_local("husbandry/qa_fishing",criterion,&tags,resolve).unwrap();assert_eq!(a.supported_criteria(),1);
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();let root=std::env::temp_dir().join(format!("tc-adv-fish-{}-{nonce}",std::process::id()));std::fs::create_dir(&root).unwrap();
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA captura avanço",123,GameMode::Survival.name()).unwrap();
    let pos=Vec3::new(3.5,41.5,8.5);let eye=Vec3::new(3.5,43.,8.5);let dir=Vec3::new(1.,-0.36,0.);let mut world=World::new(123);
    for z in 3..14{for x in 6..15{world.set_block_quiet(IVec3::new(x,40,z),WATER);world.set_block_quiet(IVec3::new(x,39,z),WATER);}}
    let mut survival=SurvivalState::new();let items=ItemRegistry::new();survival.inventory.slots.fill(Some(ItemStack::new(&items,ITEM_STONE,64)));survival.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_FISHING_ROD,1));
    save::save_game(&world,&PlayerSave::new(pos,0.,0.,pos,survival),&Default::default(),&entry.save_path).unwrap();advancement_qa::sign_new(&root,&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.advancement_scope=Some(root.clone());app.current_world=Some(entry.clone());app.load_save_from(&entry.save_path).unwrap();app.advancement_fixture=Some(Catalog::new(vec![a]).unwrap());app.screen=ShellScreen::Playing;app.fishing=Fishing::new(123);
    let land=|a:&mut App|{a.use_fishing_rod(eye,dir);for _ in 0..40{a.tick_fishing(0.05);if a.fishing.phase()==Phase::Waiting{return;}}panic!("boia não pousou");};
    land(&mut app);app.use_fishing_rod(eye,dir);assert!(app.drops.is_empty());assert_eq!(app.survival.experience.total,0);
    let original_rod=app.survival.inventory.slots[0].unwrap();let mut tries=0;let mut captured=None;
    for _ in 0..16{
        land(&mut app);for _ in 0..MAX_WAIT{app.tick_fishing(0.05);if app.fishing.phase()==Phase::Biting{break;}}
        assert_eq!(app.fishing.phase(),Phase::Biting);let xp=app.survival.experience.total;let before=app.drops.len();app.use_fishing_rod(eye,dir);tries+=1;
        assert_eq!(app.drops.len(),before+1);let reward=app.drops.last().unwrap().stack;
        if [ITEM_COD,ITEM_SALMON,ITEM_PUFFERFISH,ITEM_TROPICAL_FISH].contains(&reward.item){captured=Some(reward);assert_eq!(app.survival.experience.total,xp+3);break;}
        assert_eq!(app.survival.experience.total,xp+1);assert!(app.advancement_session.as_ref().unwrap().progress.obtained.is_empty());
    }
    let fish=captured.unwrap();assert_eq!(app.survival.inventory.slots[0].unwrap().durability.unwrap(),original_rod.durability.unwrap()-tries as u16);
    let progress=app.advancement_session.as_ref().unwrap().progress.clone();assert_eq!(progress.obtained.len(),1);assert!(app.save_game());let xp=app.survival.experience.total;
    assert_eq!(split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap().1,progress);
    let mut reopen=App::build(AudioEngine::silent_for_test);reopen.advancement_scope=Some(root.clone());reopen.current_world=Some(entry.clone());reopen.load_save_from(&entry.save_path).unwrap();
    assert_eq!(reopen.survival.experience.total,xp);assert_eq!(reopen.advancement_session.as_ref().unwrap().progress,progress);assert!(reopen.drops.iter().any(|d|d.stack==fish));
    std::fs::remove_dir_all(root).unwrap();println!("ADVANCEMENT_FISH_APP_OK early=1 full_inventory=1 real_bite=1 drop=1 xp_reward=2 reopen=1 tries={tries}");
}
