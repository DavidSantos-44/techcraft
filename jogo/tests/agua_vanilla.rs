//! Água estilo vanilla: fonte + fluxo 1–7 decaindo, oitava seca,
//! queda com restart de 7 no platô, secagem sem fonte, fronteira de
//! chunk (fluido não invade chunk ausente; malha não desenha parede
//! contra vizinho ausente nem face interna entre águas) e mar/lago
//! estável intocado pelo tick.

use jogo_voxel::block::{fluid_block, fluid_info, is_water, FluidKind, AIR, STONE, WATER};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::fluid::FluidSystem;
use jogo_voxel::math::IVec3;
use jogo_voxel::meshing::{mesh_snapshot, ChunkSnapshot};
use jogo_voxel::world::World;

/// Chão de pedra em y=40 nos chunks -2..=2, ar acima.
fn flat_world() -> World {
    let mut world = World::new(7);
    for x in -32..32 {
        for z in -32..32 {
            world.set_block_quiet(IVec3::new(x, 40, z), STONE);
        }
    }
    world
}

fn run(world: &mut World, fluids: &mut FluidSystem, ticks: usize) {
    for _ in 0..ticks {
        fluids.tick(world, 0.05);
    }
}

fn level(world: &World, p: IVec3) -> Option<u8> {
    fluid_info(world.get_block(p)).map(|(_, l, _)| l)
}

#[test]
fn plano_fonte_unica_niveis_1_a_7_e_oitava_seca() {
    let mut world = flat_world();
    let mut fluids = FluidSystem::new();
    let source = IVec3::new(8, 41, 8);
    world.set_block(source, WATER);
    fluids.notify(source);
    run(&mut world, &mut fluids, 120);
    // Eixo +X: 1..=7 decaindo, oitava seca.
    for d in 1..=7 {
        assert_eq!(
            level(&world, IVec3::new(8 + d, 41, 8)),
            Some(d as u8),
            "nível a {d} da fonte"
        );
    }
    assert_eq!(level(&world, IVec3::new(16, 41, 8)), None, "oitava seca");
    // Diagonal decai pela distância de Manhattan, não pelo raio.
    assert_eq!(level(&world, IVec3::new(11, 41, 11)), Some(6));
    assert_eq!(level(&world, IVec3::new(12, 41, 12)), None);
    // Nada acima do plano da fonte.
    for x in 0..16 {
        for z in 0..16 {
            assert!(!is_water(world.get_block(IVec3::new(x, 42, z))));
        }
    }
}

#[test]
fn queda_restart_sete_niveis_no_plato_inferior_e_secagem() {
    // Platô alto y=46 (x<8), queda, platô baixo y=40.
    let mut world = flat_world();
    for x in -16..8 {
        for z in -16..16 {
            world.set_block_quiet(IVec3::new(x, 46, z), STONE);
        }
    }
    let mut fluids = FluidSystem::new();
    let source = IVec3::new(4, 47, 8);
    world.set_block(source, WATER);
    fluids.notify(source);
    run(&mut world, &mut fluids, 150);
    // Caiu pela borda do platô e assentou no baixo (y=41).
    assert!(is_water(world.get_block(IVec3::new(8, 41, 8))), "assentou embaixo");
    // Restart: no platô inferior o alcance recomeça — 7 níveis a
    // partir do pé da queda, oitava seca.
    // Pé da queda = coluna caindo assentada; ao lado dela nasce o
    // nível 1 lateral e a sequência recomeça 1..7.
    let foot = (8..24)
        .find(|&x| {
            level(&world, IVec3::new(x, 41, 8)) == Some(1)
                && level(&world, IVec3::new(x + 1, 41, 8)) == Some(2)
        })
        .unwrap_or_else(|| panic!("restart: y41={:?} y47={:?}", (4..24).map(|x| level(&world, IVec3::new(x,41,8))).collect::<Vec<_>>(), (4..16).map(|x| level(&world, IVec3::new(x,47,8))).collect::<Vec<_>>()));
    for d in 0..7 {
        assert_eq!(
            level(&world, IVec3::new(foot + d, 41, 8)),
            Some((d + 1) as u8),
            "restart nível {}",
            d + 1
        );
    }
    assert_eq!(level(&world, IVec3::new(foot + 7, 41, 8)), None, "oitava seca embaixo");
    // Remover a fonte seca tudo, nos dois platôs.
    world.set_block(source, AIR);
    fluids.notify(source);
    run(&mut world, &mut fluids, 250);
    for x in -8..24 {
        for y in 41..=47 {
            assert!(
                !is_water(world.get_block(IVec3::new(x, y, 8))),
                "restou água em x={x} y={y}"
            );
        }
    }
}

#[test]
fn fronteira_de_chunk_fluido_nao_invade_ausente_nem_seca() {
    // Só o chunk (0,0) residente; fonte na borda leste.
    let mut world = World::new(7);
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(x, 40, z, STONE);
        }
    }
    world.insert_chunk(chunk);
    let mut fluids = FluidSystem::new();
    let source = IVec3::new(14, 41, 8);
    world.set_block(source, WATER);
    fluids.notify(source);
    run(&mut world, &mut fluids, 120);
    // Não criou chunk vizinho nem escreveu nele.
    assert!(world.chunk(ChunkPos::new(1, 0)).is_none(), "invadiu chunk ausente");
    assert_eq!(world.chunk_count(), 1);
    // Na borda residente o fluxo existe e não secou por vizinho ausente.
    assert_eq!(level(&world, IVec3::new(15, 41, 8)), Some(1));
    // Quando o vizinho carrega e é avisado, o fluxo atravessa.
    let mut east = Chunk::new(ChunkPos::new(1, 0));
    for x in 0..16 {
        for z in 0..16 {
            east.set(x, 40, z, STONE);
        }
    }
    world.insert_chunk(east);
    fluids.notify_chunk_border(&world, ChunkPos::new(1, 0));
    run(&mut world, &mut fluids, 120);
    assert_eq!(level(&world, IVec3::new(16, 41, 8)), Some(2), "atravessou após carregar");
    assert_eq!(level(&world, IVec3::new(21, 41, 8)), Some(7));
    assert_eq!(level(&world, IVec3::new(22, 41, 8)), None);
}

#[test]
fn mar_e_lago_estavel_nao_mudam_com_tick() {
    // Bloco de fontes 8×3×8 sobre pedra (mar/lago gerado): avisar a
    // borda e rodar não altera nenhuma célula nem cria fluxo fora.
    let mut world = flat_world();
    let mut before = Vec::new();
    for x in 4..12 {
        for y in 41..=43 {
            for z in 4..12 {
                world.set_block_quiet(IVec3::new(x, y, z), WATER);
                before.push((IVec3::new(x, y, z), WATER));
            }
        }
    }
    // Parede de pedra ao redor na altura da água: lago contido.
    for x in 3..13 {
        for y in 41..=43 {
            world.set_block_quiet(IVec3::new(x, y, 3), STONE);
            world.set_block_quiet(IVec3::new(x, y, 12), STONE);
        }
    }
    for z in 3..13 {
        for y in 41..=43 {
            world.set_block_quiet(IVec3::new(3, y, z), STONE);
            world.set_block_quiet(IVec3::new(12, y, z), STONE);
        }
    }
    let mut fluids = FluidSystem::new();
    fluids.notify(IVec3::new(4, 43, 4));
    fluids.notify(IVec3::new(11, 41, 11));
    run(&mut world, &mut fluids, 120);
    for (p, id) in before {
        assert_eq!(world.get_block(p), id, "lago mudou em {p:?}");
    }
    assert!(!is_water(world.get_block(IVec3::new(4, 44, 4))), "subiu acima do lago");
}

#[test]
fn malha_sem_parede_na_fronteira_nem_face_interna_entre_aguas() {
    // Coluna de água na borda leste do chunk (0,0), vizinho ausente:
    // nenhuma face lateral para o lado ausente (parede de malha).
    let mut world = World::new(7);
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    for y in 40..=43 {
        chunk.set(15, y, 8, WATER);
    }
    // Fluxo encostado na fonte: face interna fonte×fluxo não desenha.
    chunk.set(14, 40, 8, fluid_block(FluidKind::Water, 1, false));
    world.insert_chunk(chunk);
    let chunk = world.chunk(ChunkPos::new(0, 0)).unwrap();
    let snap = ChunkSnapshot::capture_resident(
        chunk,
        |p| world.get_block(p),
        |p| world.get_light(p),
        |p| world.is_resident(p),
    );
    let mesh = mesh_snapshot(&snap, &world.registry);
    // Conta quads transparentes com normal +X na borda x=16 (parede).
    let mut wall = 0;
    for quad in mesh.transparent_indices.chunks(6) {
        let v = &mesh.transparent_vertices[quad[0] as usize];
        if v.normal == [1.0, 0.0, 0.0] && (v.position[0] - 16.0).abs() < 0.01 {
            wall += 1;
        }
    }
    assert_eq!(wall, 0, "parede de malha contra vizinho ausente");
    // Com vizinho presente e seco, a face da borda volta a existir.
    let mut east = Chunk::new(ChunkPos::new(1, 0));
    east.set(0, 40, 8, STONE);
    world.insert_chunk(east);
    let chunk = world.chunk(ChunkPos::new(0, 0)).unwrap();
    let snap = ChunkSnapshot::capture_resident(
        chunk,
        |p| world.get_block(p),
        |p| world.get_light(p),
        |p| world.is_resident(p),
    );
    let mesh = mesh_snapshot(&snap, &world.registry);
    let mut wall = 0;
    for quad in mesh.transparent_indices.chunks(6) {
        let v = &mesh.transparent_vertices[quad[0] as usize];
        if v.normal == [1.0, 0.0, 0.0] && (v.position[0] - 16.0).abs() < 0.01 {
            wall += 1;
        }
    }
    assert!(wall >= 1, "face legítima da borda sumiu: {wall}");
}

