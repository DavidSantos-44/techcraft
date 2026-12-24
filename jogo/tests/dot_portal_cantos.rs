//! Exercita a mira/ignição usada pelo clique do isqueiro e a revalidação.
use jogo_voxel::{
    block::{AIR, OBSIDIAN, STONE},
    chunk::{Chunk, ChunkPos},
    dimension::{
        extinguish_broken_portals, ignite_portal, portal_frame_at, PortalAxis, PortalFrame,
        PortalTravel, PORTAL_MAX_SIZE,
    },
    item::{ItemRegistry, ItemStack, ITEM_FLINT_AND_STEEL},
    math::{IVec3, Vec3},
    raycast::raycast_selection,
    survival::{damage_held_tool, GameMode, SurvivalState},
    world::World,
};

fn fixture(axis: PortalAxis) -> (World, PortalFrame) {
    let mut world = World::new(91);
    world.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    let frame = PortalFrame {
        axis,
        min: IVec3::new(8, 80, 8),
        width: 4,
        height: 5,
    };
    for i in 0..2 {
        for j in [-1, 3] {
            world.set_block_quiet(frame.interior_cell(i, j), OBSIDIAN);
        }
    }
    for j in 0..3 {
        for i in [-1, 2] {
            world.set_block_quiet(frame.interior_cell(i, j), OBSIDIAN);
        }
    }
    (world, frame)
}

const CORNERS: [(i32, i32); 4] = [(-1, -1), (2, -1), (-1, 3), (2, 3)];

fn click(world: &mut World, frame: PortalFrame) -> Option<PortalFrame> {
    let pos = frame.min;
    let hit = raycast_selection(
        world,
        Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 1.62, pos.z as f32 + 0.5),
        Vec3::new(0., -1., 0.),
        4.,
    )
    .expect("mira na base da moldura");
    assert_eq!(hit.block, frame.interior_cell(0, -1));
    assert_eq!(hit.place_pos(), frame.min);
    assert_eq!(hit.id, OBSIDIAN);
    let registry = ItemRegistry::new();
    let mut state = SurvivalState::new();
    assert_eq!(state.mode, GameMode::Survival);
    state.inventory.slots[0] = Some(ItemStack::new(&registry, ITEM_FLINT_AND_STEEL, 1));
    let uses = state.inventory.held().unwrap().durability.unwrap();
    // Mesmo núcleo e débito de uso do clique mais direto do renderer.
    let result = ignite_portal(world, hit.place_pos());
    if result.is_some() {
        assert!(!damage_held_tool(&mut state, &registry));
    }
    assert_eq!(
        state.inventory.held().unwrap().durability,
        Some(uses - u16::from(result.is_some()))
    );
    result
}

#[test]
fn ignicao_com_dez_obsidianas_ignora_material_dos_cantos_em_x_e_z() {
    let mut observed = vec![];
    for axis in [PortalAxis::X, PortalAxis::Z] {
        for id in [AIR, STONE] {
            let (mut world, frame) = fixture(axis);
            for (i, j) in CORNERS {
                world.set_block_quiet(frame.interior_cell(i, j), id);
            }
            let actual = click(&mut world, frame);
            observed.push(actual.is_some());
            if let Some(actual) = actual {
                assert_eq!(
                    (actual.axis, actual.min, actual.width, actual.height),
                    (axis, frame.min, 4, 5)
                );
                for cell in actual.interior_cells() {
                    assert_eq!(world.get_block(cell), axis.portal_block());
                }
                for (i, j) in CORNERS {
                    assert_eq!(world.get_block(frame.interior_cell(i, j)), id);
                }
            }
        }
    }
    // Ordem: X ar, X pedra, Z ar, Z pedra. Baseline: true,false,true,false.
    assert_eq!(observed, [true; 4]);
}

#[test]
fn trocar_canto_nao_apaga_mas_quebrar_aresta_sim() {
    for axis in [PortalAxis::X, PortalAxis::Z] {
        let (mut world, frame) = fixture(axis);
        click(&mut world, frame).unwrap();
        for (i, j) in CORNERS {
            let c = frame.interior_cell(i, j);
            world.set_block_quiet(c, STONE);
            assert!(extinguish_broken_portals(&mut world, c).is_empty());
            assert!(portal_frame_at(&world, frame.min).is_some());
        }
        let edge = frame.interior_cell(0, 3);
        world.set_block_quiet(edge, AIR);
        assert_eq!(extinguish_broken_portals(&mut world, edge).len(), 6);
        assert!(frame
            .interior_cells()
            .iter()
            .all(|&c| world.get_block(c) == AIR));
    }
}

#[test]
fn cantos_nao_substituem_aresta_nem_desobstruem_interior() {
    for axis in [PortalAxis::X, PortalAxis::Z] {
        for (along, up) in [(-1, 1), (2, 1), (1, -1), (0, 3), (1, 1)] {
            let (mut world, frame) = fixture(axis);
            for (i, j) in CORNERS {
                world.set_block_quiet(frame.interior_cell(i, j), STONE);
            }
            world.set_block_quiet(frame.interior_cell(along, up), STONE);
            assert!(click(&mut world, frame).is_none(), "{axis:?} {along},{up}");
            assert!(frame
                .interior_cells()
                .iter()
                .all(|&c| world.get_block(c) != axis.portal_block()));
        }
    }
}

#[test]
fn limites_do_motor_e_oitenta_ticks_de_transito_permanecem() {
    for axis in [PortalAxis::X, PortalAxis::Z] {
        let (world, frame) = fixture(axis);
        for (width, height) in [
            (3, 5),
            (4, 4),
            (PORTAL_MAX_SIZE + 1, 5),
            (4, PORTAL_MAX_SIZE + 1),
        ] {
            assert!(!PortalFrame {
                width,
                height,
                ..frame
            }
            .is_valid(&world, false));
        }
    }
    let mut travel = PortalTravel::default();
    for _ in 0..79 {
        assert!(!travel.tick(true, false, 0.05));
    }
    assert!(travel.tick(true, false, 0.05));
}
