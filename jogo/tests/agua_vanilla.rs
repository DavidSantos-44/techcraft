//! Água estilo vanilla: fonte + fluxo 1–7 decaindo, oitava seca,
//! queda com restart de 7 no platô, secagem sem fonte, fronteira de
//! chunk (fluido não invade chunk ausente; malha não desenha parede
//! contra vizinho ausente nem face interna entre águas) e mar/lago
//! estável intocado pelo tick.

use jogo_voxel::block::{
    fluid_block, fluid_info, is_water, FluidKind, AIR, CACTUS, DEAD_BUSH, FLOWER, LAVA, LEAVES,
    OBSIDIAN, SAPLING, STONE, SUGAR_CANE, TALL_GRASS, WATER, WHEAT_3,
};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::drops::{update_drops, update_xp_orbs, DroppedItem, XpOrb};
use jogo_voxel::item::{Inventory, ItemRegistry, ItemStack, ITEM_STONE};
use jogo_voxel::fluid::{flow_push, FluidSystem};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{update_mobs, Mob, MobKind};
use jogo_voxel::physics::Player;
use jogo_voxel::meshing::{
    mask_is_resident, mesh_snapshot, mesh_snapshot_sections, resident_mask, ChunkSnapshot, Mesh,
};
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


/// Chunk com chão de pedra em y=40 (o recorte exato da revisão).
fn chunk_chao(pos: ChunkPos) -> Chunk {
    let mut chunk = Chunk::new(pos);
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(x, 40, z, STONE);
        }
    }
    chunk
}

#[test]
fn fronteira_fluxo_retoma_do_chunk_novo_para_o_vizinho_seco() {
    // Sentido inverso ao de `fronteira_de_chunk_...`: chunk (0,0)
    // já carregado e seco, chunk (1,0) chega com fonte na borda
    // oeste (16,41,8). A notificação tem de acordar a célula de
    // DENTRO do chunk novo, não só a coluna do vizinho antigo.
    let mut world = World::new(7);
    world.insert_chunk(chunk_chao(ChunkPos::new(0, 0)));
    let mut east = chunk_chao(ChunkPos::new(1, 0));
    east.set(0, 41, 8, WATER);
    world.insert_chunk(east);
    let mut fluids = FluidSystem::new();
    fluids.notify_chunk_border(&world, ChunkPos::new(1, 0));
    assert_eq!(fluids.pending(), 1, "só a fonte ativa entra na fila");
    let mut changes = 0;
    for _ in 0..120 {
        changes += fluids.tick(&mut world, 0.05).len();
    }
    assert!(changes > 0, "fluxo não retomou");
    // Atravessou para o vizinho seco decaindo 1..7, oitava seca.
    for d in 1..=7 {
        assert_eq!(
            level(&world, IVec3::new(16 - d, 41, 8)),
            Some(d as u8),
            "nível a {d} da fonte, lado oeste"
        );
    }
    assert_eq!(level(&world, IVec3::new(8, 41, 8)), None, "oitava seca");
    // E também espalhou dentro do próprio chunk novo.
    assert_eq!(level(&world, IVec3::new(17, 41, 8)), Some(1));
}

#[test]
fn fronteira_sem_vizinho_segue_congelada() {
    // Chunk novo sozinho (vizinho ausente): a fonte da borda não
    // acorda nem invade o vazio — congela até o vizinho carregar.
    let mut world = World::new(7);
    let mut east = chunk_chao(ChunkPos::new(1, 0));
    east.set(0, 41, 8, WATER);
    world.insert_chunk(east);
    let mut fluids = FluidSystem::new();
    fluids.notify_chunk_border(&world, ChunkPos::new(1, 0));
    assert_eq!(fluids.pending(), 0);
    run(&mut world, &mut fluids, 120);
    assert!(world.chunk(ChunkPos::new(0, 0)).is_none(), "invadiu ausente");
    assert_eq!(level(&world, IVec3::new(17, 41, 8)), None, "acordou sem vizinho");
}

#[test]
fn fronteira_reavalia_suspensas_sem_acordar_estavel() {
    // Fluxo suspenso de dentro sem sustento: vizinho seco carrega,
    // ele seca (antes congelava para sempre ou nem era visitado).
    let mut world = World::new(7);
    world.insert_chunk(chunk_chao(ChunkPos::new(0, 0)));
    let mut east = chunk_chao(ChunkPos::new(1, 0));
    east.set(0, 41, 8, fluid_block(FluidKind::Water, 3, false));
    world.insert_chunk(east);
    let mut fluids = FluidSystem::new();
    fluids.notify_chunk_border(&world, ChunkPos::new(1, 0));
    run(&mut world, &mut fluids, 30);
    assert_eq!(level(&world, IVec3::new(16, 41, 8)), None, "fluxo sem sustento secou");

    // Água infinita atravessando a borda: fluxo de dentro com fonte
    // dos dois lados (uma no vizinho antigo) vira fonte.
    let mut world = World::new(7);
    let mut west = chunk_chao(ChunkPos::new(0, 0));
    west.set(15, 41, 8, WATER);
    world.insert_chunk(west);
    let mut east = chunk_chao(ChunkPos::new(1, 0));
    east.set(0, 41, 8, fluid_block(FluidKind::Water, 3, false));
    east.set(1, 41, 8, WATER);
    world.insert_chunk(east);
    let mut fluids = FluidSystem::new();
    fluids.notify_chunk_border(&world, ChunkPos::new(1, 0));
    run(&mut world, &mut fluids, 30);
    assert_eq!(level(&world, IVec3::new(16, 41, 8)), Some(0), "virou fonte");

    // Interação água×lava encostada na borda resolve ao carregar.
    let mut world = World::new(7);
    let mut west = chunk_chao(ChunkPos::new(0, 0));
    west.set(15, 41, 8, WATER);
    world.insert_chunk(west);
    let mut east = chunk_chao(ChunkPos::new(1, 0));
    east.set(0, 41, 8, LAVA);
    world.insert_chunk(east);
    let mut fluids = FluidSystem::new();
    fluids.notify_chunk_border(&world, ChunkPos::new(1, 0));
    run(&mut world, &mut fluids, 30);
    assert_eq!(
        world.get_block(IVec3::new(16, 41, 8)),
        OBSIDIAN,
        "lava fonte + água na borda = obsidiana"
    );
}

#[test]
fn fronteira_mar_estavel_nao_enfileira_nada() {
    // Equivalente contido do recorte de oceano da revisão (9 chunks
    // de mar, notificação enfileirava 3.949 entradas): mar de
    // fontes assentado dos dois lados de todas as bordas não
    // enfileira célula nenhuma e o tick não muda nada.
    let mut world = World::new(7);
    for cx in -1..=1 {
        for cz in -1..=1 {
            for x in cx * 16..cx * 16 + 16 {
                for z in cz * 16..cz * 16 + 16 {
                    world.set_block_quiet(IVec3::new(x, 40, z), STONE);
                    for y in 41..=90 {
                        world.set_block_quiet(IVec3::new(x, y, z), WATER);
                    }
                }
            }
        }
    }
    assert_eq!(world.chunk_count(), 9);
    let mut fluids = FluidSystem::new();
    fluids.notify_chunk_border(&world, ChunkPos::new(0, 0));
    assert_eq!(fluids.pending(), 0, "mar estável acordou");
    let mut changes = 0;
    for _ in 0..120 {
        changes += fluids.tick(&mut world, 0.05).len();
    }
    assert_eq!(changes, 0);
    assert_eq!(level(&world, IVec3::new(15, 90, 8)), Some(0));
    assert_eq!(level(&world, IVec3::new(16, 41, 8)), Some(0));
}

#[test]
fn malha_pedra_na_borda_conserva_face_contra_ausente_e_seco() {
    // Pedra isolada (15,41,8) com vizinho leste ausente: a
    // supressão de parede é só do fluido — a pedra conserva as 6
    // faces do snapshot normal, inclusive a +X da borda.
    let mut world = World::new(7);
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    chunk.set(15, 41, 8, STONE);
    world.insert_chunk(chunk);
    let normais = |world: &World, resident: bool| {
        let chunk = world.chunk(ChunkPos::new(0, 0)).unwrap();
        let snap = if resident {
            ChunkSnapshot::capture_resident(
                chunk,
                |p| world.get_block(p),
                |p| world.get_light(p),
                |p| world.is_resident(p),
            )
        } else {
            ChunkSnapshot::capture(chunk, |p| world.get_block(p), |p| world.get_light(p))
        };
        let mesh = mesh_snapshot(&snap, &world.registry);
        mesh.indices
            .chunks(6)
            .map(|quad| mesh.vertices[quad[0] as usize].normal)
            .collect::<Vec<_>>()
    };
    let normal = normais(&world, false);
    assert_eq!(normal.len(), 6, "snapshot normal: 6 faces");
    let ausente = normais(&world, true);
    assert_eq!(ausente.len(), 6, "vizinho ausente apagou face da pedra: {ausente:?}");
    assert!(ausente.contains(&[1.0, 0.0, 0.0]), "face +X da borda sumiu");
    // Vizinho presente e seco: continua 6, com a +X.
    world.insert_chunk(Chunk::new(ChunkPos::new(1, 0)));
    let seco = normais(&world, true);
    assert_eq!(seco.len(), 6, "vizinho seco: {seco:?}");
    assert!(seco.contains(&[1.0, 0.0, 0.0]), "face +X não voltou com vizinho seco");
}

#[test]
fn fronteira_fonte_encostada_em_fonte_ativa_acorda() {
    // Fonte×fonte na borda não é sinônimo de estável: com ar ao
    // longo da borda, as duas acordam e espalham.
    let mut world = World::new(7);
    let mut west = chunk_chao(ChunkPos::new(0, 0));
    west.set(15, 41, 8, WATER);
    world.insert_chunk(west);
    let mut east = chunk_chao(ChunkPos::new(1, 0));
    east.set(0, 41, 8, WATER);
    world.insert_chunk(east);
    let mut fluids = FluidSystem::new();
    fluids.notify_chunk_border(&world, ChunkPos::new(1, 0));
    assert_eq!(fluids.pending(), 2, "as duas fontes ativas acordam");
    run(&mut world, &mut fluids, 30);
    assert_eq!(level(&world, IVec3::new(15, 41, 7)), Some(1));
    assert_eq!(level(&world, IVec3::new(16, 41, 7)), Some(1));

    // Lava fonte×fonte cercada de pedra, água só por cima da de
    // dentro: a de dentro vira obsidiana, a de fora fica lava.
    let mut world = World::new(7);
    let mut west = chunk_chao(ChunkPos::new(0, 0));
    west.set(15, 41, 8, LAVA);
    west.set(14, 41, 8, STONE);
    west.set(15, 41, 7, STONE);
    west.set(15, 41, 9, STONE);
    west.set(15, 42, 8, STONE);
    world.insert_chunk(west);
    let mut east = chunk_chao(ChunkPos::new(1, 0));
    east.set(0, 41, 8, LAVA);
    east.set(1, 41, 8, STONE);
    east.set(0, 41, 7, STONE);
    east.set(0, 41, 9, STONE);
    east.set(0, 42, 8, WATER);
    east.set(1, 42, 8, STONE);
    east.set(0, 42, 7, STONE);
    east.set(0, 42, 9, STONE);
    world.insert_chunk(east);
    let mut fluids = FluidSystem::new();
    fluids.notify_chunk_border(&world, ChunkPos::new(1, 0));
    run(&mut world, &mut fluids, 30);
    assert_eq!(world.get_block(IVec3::new(16, 41, 8)), OBSIDIAN);
    assert_eq!(world.get_block(IVec3::new(15, 41, 8)), LAVA);
}

/// Quads transparentes como (normal, min, max) dos vértices.
fn quads_transparentes(mesh: &Mesh) -> Vec<([f32; 3], [f32; 3], [f32; 3])> {
    mesh.transparent_indices
        .chunks(6)
        .map(|quad| {
            let mut min = [f32::MAX; 3];
            let mut max = [f32::MIN; 3];
            for &idx in quad {
                let p = mesh.transparent_vertices[idx as usize].position;
                for a in 0..3 {
                    min[a] = min[a].min(p[a]);
                    max[a] = max[a].max(p[a]);
                }
            }
            (mesh.transparent_vertices[quad[0] as usize].normal, min, max)
        })
        .collect()
}

/// Malha de um chunk (0,0) com chão de pedra em y=40 e os blocos
/// dados, capturada pelo caminho residente de produção.
fn malha_com(blocos: &[(i32, i32, i32, jogo_voxel::block::BlockId)]) -> Mesh {
    let mut world = World::new(7);
    let mut chunk = chunk_chao(ChunkPos::new(0, 0));
    for &(x, y, z, id) in blocos {
        chunk.set(x, y, z, id);
    }
    world.insert_chunk(chunk);
    let chunk = world.chunk(ChunkPos::new(0, 0)).unwrap();
    let snap = ChunkSnapshot::capture_resident(
        chunk,
        |p| world.get_block(p),
        |p| world.get_light(p),
        |p| world.is_resident(p),
    );
    mesh_snapshot(&snap, &world.registry)
}

#[test]
fn agua_usa_aresta_continua_sem_parede_interna_entre_niveis() {
    let n = |l| fluid_block(FluidKind::Water, l, false);
    for high in [n(1), WATER] {
        let m = malha_com(&[(6,41,8,high),(7,41,8,n(2))]);
        let top = |bound: [f32; 3]| m.transparent_vertices.iter().filter(|v|
            v.normal[1]>0.0 && v.position[0]==bound[0] && v.position[2]==bound[2]
        ).map(|v| v.position[1]).collect::<Vec<_>>();
        // Heights Java: fonte tem 8/9 e peso 10; fluxo usa amount/9.
        // Os dois espaços de ar no canto têm peso 1 cada.
        let y = 41.0 + if high == WATER { (80.0 + 6.0)/117.0 } else { 13.0/36.0 };
        for z in [8.0,9.0] {
            let edge = top([7.0,0.0,z]);
            assert_eq!(edge.len(),2);
            assert!(edge.iter().all(|&v| (v-y).abs()<1e-4), "{edge:?}");
        }
        assert!(m.transparent_vertices.iter().any(|v| v.normal[1]>0.0 && v.normal[0]>0.0));
        assert!(!quads_transparentes(&m).iter().any(|(n,l,h)| n[0]!=0.0 && n[1]==0.0 && l[0]==7.0 && h[0]==7.0));
    }
}

#[test]
fn degrau_sem_coluna_na_costura_nao_ganha_rampa_artificial() {
    let n = |l| fluid_block(FluidKind::Water, l, false);
    for (y, high) in [(42, WATER), (42, n(1)), (48, WATER), (48, n(1))] {
        for junction in [AIR,STONE] {
            let mut w = World::new(7);
            let mut west = chunk_chao(ChunkPos::new(0,0));
            west.set(15,y-1,8,STONE);
            west.set(15,y,8,high);
            let mut east = chunk_chao(ChunkPos::new(1,0));
            east.set(0,y-1,8,n(2));
            east.set(0,y,8,junction);
            w.insert_chunks_batch(vec![west,east]);
            for side in [0,1] {
                let chunk=w.chunk(ChunkPos::new(side,0)).unwrap();
                let mask=resident_mask(chunk.pos,|p|w.contains_chunk(p));
                let snap=ChunkSnapshot::capture_resident(chunk,|p|w.get_block(p),|p|w.get_light(p),|p|mask_is_resident(mask,chunk.pos,p));
                let ms=mesh_snapshot_sections(&snap,&w.registry);
                let mesh=&ms[(if side==0 {y} else {y-1}) as usize/16];
                let edge:Vec<_>=mesh.transparent_vertices.iter().filter(|v|v.normal[1]>0.0 && v.position[0]==16.0 && (v.position[2]==8.0||v.position[2]==9.0)).collect();
                assert_eq!(edge.len(),2);
                // Mesmo com ar no desnível, não existe ligação vertical
                // entre estes dois voxels: a renderização Java não fabrica água.
                assert!(edge.iter().all(|v| if side==0 {v.position[1]>y as f32} else {v.position[1]<y as f32}));
                if junction==AIR && side==0 {
                    let h = if high == WATER {(80.0/9.0)/12.0} else {(7.0/9.0)/3.0};
                    assert!(edge.iter().all(|v| (v.position[1]-y as f32-h).abs()<1e-5));
                    assert!(quads_transparentes(mesh).iter().any(|(n,l,h)| *n==[1.0,0.0,0.0] && l[0]==16.0 && h[0]==16.0));
                }
            }
        }
    }
}
#[test]
fn lava_mantem_faixa_no_desnivel() {
    // Lava segue a mesma regra (passo de nível maior): nível 1
    // (topo 41,875) × nível 2 (topo 41,625) fecha 0,25 de faixa.
    let lava = |l: u8| fluid_block(FluidKind::Lava, l, false);
    let mesh = malha_com(&[(6, 41, 8, lava(1)), (7, 41, 8, lava(2))]);
    let quads = quads_transparentes(&mesh);
    let faixa: Vec<_> = quads
        .iter()
        .filter(|(n, min, max)| {
            *n == [1.0, 0.0, 0.0]
                && (min[0] - 7.0).abs() < 1e-4
                && (min[2] - 8.0).abs() < 1e-4
                && (max[2] - 9.0).abs() < 1e-4
        })
        .collect();
    assert_eq!(faixa.len(), 1, "faixa do desnível da lava: {faixa:?}");
    let (_, min, max) = faixa[0];
    assert!((min[1] - 41.625).abs() < 1e-4 && (max[1] - 41.875).abs() < 1e-4);
}

#[test]
fn captura_com_mascara_u16_identica_a_consulta_por_celula() {
    // A máscara local u16 (8 consultas de vizinho) substitui a
    // consulta de residência por célula de borda na captura de
    // produção: snapshot (82.944 voxels com a borda) e malhas por
    // seção têm de sair idênticos nos cenários completo, ausente e
    // parcial, em terra e em oceano.
    for oceano in [false, true] {
        for presentes in [0u16, 0b111_101_111, 0b000_101_010, 0b101_000_101] {
            let mut world = World::new(7);
            for cx in -1..=1 {
                for cz in -1..=1 {
                    if presentes & (1 << ((cz + 1) * 3 + (cx + 1))) == 0 && (cx, cz) != (0, 0) {
                        continue;
                    }
                    for x in cx * 16..cx * 16 + 16 {
                        for z in cz * 16..cz * 16 + 16 {
                            world.set_block_quiet(IVec3::new(x, 40, z), STONE);
                            if oceano {
                                for y in 41..=60 {
                                    world.set_block_quiet(IVec3::new(x, y, z), WATER);
                                }
                            }
                        }
                    }
                }
            }
            // Fluxo encostado nas quatro bordas do chunk central:
            // exercita o espelho de vizinho ausente e a faixa do
            // desnível contra vizinho presente mais baixo.
            let nivel = |l: u8| fluid_block(FluidKind::Water, l, false);
            world.set_block_quiet(IVec3::new(15, 41, 8), nivel(1));
            world.set_block_quiet(IVec3::new(0, 41, 8), nivel(2));
            world.set_block_quiet(IVec3::new(8, 41, 15), nivel(1));
            world.set_block_quiet(IVec3::new(8, 41, 0), nivel(3));
            if !oceano {
                // Só onde o vizinho existe (senão o set criaria o chunk).
                if presentes & (1 << 5) != 0 {
                    world.set_block_quiet(IVec3::new(16, 41, 8), nivel(2));
                }
                if presentes & (1 << 3) != 0 {
                    world.set_block_quiet(IVec3::new(-1, 41, 8), nivel(1));
                }
                if presentes & (1 << 7) != 0 {
                    world.set_block_quiet(IVec3::new(8, 41, 16), nivel(2));
                }
                if presentes & (1 << 1) != 0 {
                    world.set_block_quiet(IVec3::new(8, 41, -1), nivel(1));
                }
            }
            let pos = ChunkPos::new(0, 0);
            let chunk = world.chunk(pos).unwrap();
            let antiga = ChunkSnapshot::capture_tinted_resident(
                chunk,
                |p| world.get_block(p),
                |p| world.get_light(p),
                Some(7),
                |p| world.is_resident(p),
            );
            let mascara = resident_mask(pos, |p| world.chunk(p).is_some());
            let nova = ChunkSnapshot::capture_tinted_resident(
                chunk,
                |p| world.get_block(p),
                |p| world.get_light(p),
                Some(7),
                |p| mask_is_resident(mascara, pos, p),
            );
            for y in 0..256 {
                for z in -1..=16 {
                    for x in -1..=16 {
                        assert_eq!(
                            antiga.block_local(x, y, z),
                            nova.block_local(x, y, z),
                            "snapshot difere em ({x},{y},{z}) oceano={oceano} presentes={presentes:09b}"
                        );
                    }
                }
            }
            assert!(
                mesh_snapshot_sections(&antiga, &world.registry)
                    == mesh_snapshot_sections(&nova, &world.registry),
                "malhas por seção diferem oceano={oceano} presentes={presentes:09b}"
            );
        }
    }
}

#[test]
fn agua_quebra_plantas_ao_espalhar_e_registra_drop() {
    // Plantas no caminho lateral e abaixo da queda; folha e cacto
    // (sólidos/waterloggable) ficam, como no vanilla.
    let mut world = flat_world();
    let source = IVec3::new(8, 41, 8);
    world.set_block(source, WATER);
    let plantas = [
        (IVec3::new(9, 41, 8), DEAD_BUSH),
        (IVec3::new(10, 41, 8), TALL_GRASS),
        (IVec3::new(11, 41, 8), FLOWER),
        (IVec3::new(12, 41, 8), WHEAT_3),
        (IVec3::new(13, 41, 8), SAPLING),
        (IVec3::new(14, 41, 8), SUGAR_CANE),
        (IVec3::new(8, 41, 10), DEAD_BUSH), // abaixo de fonte alta
    ];
    for (pos, id) in plantas {
        world.set_block_quiet(pos, id);
    }
    world.set_block_quiet(IVec3::new(8, 43, 10), WATER);
    world.set_block_quiet(IVec3::new(7, 41, 8), LEAVES);
    world.set_block_quiet(IVec3::new(8, 41, 7), CACTUS);
    let mut fluids = FluidSystem::new();
    fluids.notify(source);
    fluids.notify(IVec3::new(8, 43, 10));
    run(&mut world, &mut fluids, 160);
    for (pos, id) in plantas {
        assert!(is_water(world.get_block(pos)), "planta {id:?} em {pos:?} não quebrou");
    }
    assert_eq!(world.get_block(IVec3::new(7, 41, 8)), LEAVES, "folha fica");
    assert_eq!(world.get_block(IVec3::new(8, 41, 7)), CACTUS, "cacto fica");
    // Cada planta quebrada registrada uma vez para o drop da casca.
    let mut broken = fluids.take_broken_plants();
    broken.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
    let mut esperado: Vec<_> = plantas.to_vec();
    esperado.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
    assert_eq!(broken, esperado);
    assert!(fluids.take_broken_plants().is_empty(), "take esvazia");
}

#[test]
fn correnteza_empurra_entidades_e_fonte_parada_nao() {
    // Canal: fonte em x=8, fluxo 1..7 para +X cercado de pedra.
    let mut world = flat_world();
    for x in 4..20 {
        for z in [7, 9] {
            world.set_block_quiet(IVec3::new(x, 41, z), STONE);
            world.set_block_quiet(IVec3::new(x, 42, z), STONE);
        }
    }
    world.set_block_quiet(IVec3::new(7, 41, 8), STONE);
    world.set_block_quiet(IVec3::new(7, 42, 8), STONE);
    world.set_block_quiet(IVec3::new(8, 41, 8), WATER);
    for d in 1..=7 {
        world.set_block_quiet(
            IVec3::new(8 + d, 41, 8),
            fluid_block(FluidKind::Water, d as u8, false),
        );
    }
    // Vetor: no fluxo aponta +X; na fonte cercada por fluxo/pedra
    // empurra fraco para o fluxo; lago de fontes não empurra.
    let push = flow_push(&world, Vec3::new(10.5, 41.0, 8.5));
    assert!(push.x > 0.2 && push.z.abs() < 0.01, "push={push:?}");
    let mut lake = flat_world();
    for x in 6..12 {
        for z in 6..12 {
            lake.set_block_quiet(IVec3::new(x, 41, z), WATER);
        }
    }
    assert_eq!(flow_push(&lake, Vec3::new(8.5, 41.0, 8.5)), Vec3::ZERO);

    // Jogador parado no fluxo é levado para +X; no lago, não sai.
    let mut player = Player::new(Vec3::new(10.5, 41.0, 8.5));
    for _ in 0..60 {
        player.update(&world, Vec3::ZERO, false, false, 1.0 / 60.0);
    }
    assert!(player.pos.x > 11.0, "jogador não foi empurrado: {:?}", player.pos);
    let mut player = Player::new(Vec3::new(8.5, 41.0, 8.5));
    for _ in 0..60 {
        player.update(&lake, Vec3::ZERO, false, false, 1.0 / 60.0);
    }
    assert!((player.pos.x - 8.5).abs() < 0.01, "lago empurrou: {:?}", player.pos);

    // Mob no fluxo também é levado para +X (mesmo vagando).
    let mut mobs = vec![Mob::new(MobKind::Pig, Vec3::new(10.5, 41.0, 8.5), 42)];
    for _ in 0..120 {
        update_mobs(&mut mobs, &world, Vec3::new(10.5, 41.0, 12.5), true, 1.0, 1.0 / 60.0);
    }
    assert_eq!(mobs.len(), 1);
    assert!(mobs[0].pos.x > 11.0, "mob não foi empurrado: {:?}", mobs[0].pos);
}

#[test]
fn escoamento_avanca_uma_celula_a_cada_cinco_ticks() {
    // Vanilla: água atualiza a cada 5 ticks de jogo. O primeiro
    // passo sai ao avisar; daí em diante, uma célula a cada 5.
    let mut world = flat_world();
    let source = IVec3::new(8, 41, 8);
    world.set_block(source, WATER);
    let mut fluids = FluidSystem::new();
    fluids.notify(source);
    run(&mut world, &mut fluids, 1);
    assert_eq!(level(&world, IVec3::new(9, 41, 8)), Some(1));
    assert_eq!(level(&world, IVec3::new(10, 41, 8)), None, "cedo demais");
    run(&mut world, &mut fluids, 4);
    assert_eq!(level(&world, IVec3::new(10, 41, 8)), None, "antes dos 5 ticks");
    run(&mut world, &mut fluids, 1);
    assert_eq!(level(&world, IVec3::new(10, 41, 8)), Some(2));
    assert_eq!(level(&world, IVec3::new(11, 41, 8)), None);
    run(&mut world, &mut fluids, 5);
    assert_eq!(level(&world, IVec3::new(11, 41, 8)), Some(3));
    // Queda também respeita o atraso: uma célula a cada 5 ticks.
    let mut world = flat_world();
    let source = IVec3::new(8, 46, 8);
    world.set_block(source, WATER);
    let mut fluids = FluidSystem::new();
    fluids.notify(source);
    run(&mut world, &mut fluids, 1);
    assert!(is_water(world.get_block(IVec3::new(8, 45, 8))));
    run(&mut world, &mut fluids, 4);
    assert!(!is_water(world.get_block(IVec3::new(8, 44, 8))), "queda rápida demais");
    run(&mut world, &mut fluids, 1);
    assert!(is_water(world.get_block(IVec3::new(8, 44, 8))));
}

fn canal_correnteza() -> World {
    let mut world = flat_world();
    for x in 4..20 {
        for z in [7, 9] {
            world.set_block_quiet(IVec3::new(x, 41, z), STONE);
            world.set_block_quiet(IVec3::new(x, 42, z), STONE);
        }
    }
    world.set_block_quiet(IVec3::new(7, 41, 8), STONE);
    world.set_block_quiet(IVec3::new(7, 42, 8), STONE);
    world.set_block_quiet(IVec3::new(8, 41, 8), WATER);
    for d in 1..=7 {
        world.set_block_quiet(
            IVec3::new(8 + d, 41, 8),
            fluid_block(FluidKind::Water, d as u8, false),
        );
    }
    world
}

#[test]
fn correnteza_transporta_item_e_orbe_sem_atravessar_parede() {
    let registry = ItemRegistry::new();
    let mut inventory = Inventory::new();
    let far = Vec3::new(40.0, 41.0, 40.0);

    // Item em repouso no piso do canal é levado para +X; no lago, não.
    let world = canal_correnteza();
    let mut drops = vec![DroppedItem::new(
        ItemStack::new(&registry, ITEM_STONE, 1),
        Vec3::new(10.5, 41.15, 8.5),
        Vec3::ZERO,
    )];
    for _ in 0..20 {
        update_drops(&mut drops, &world, far, &mut inventory, &registry, 0.05);
    }
    assert!(drops[0].pos.x > 11.0, "item não transportado: {:?}", drops[0].pos);

    let mut lake = flat_world();
    for x in 6..12 {
        for z in 6..12 {
            lake.set_block_quiet(IVec3::new(x, 41, z), WATER);
        }
    }
    let mut drops = vec![DroppedItem::new(
        ItemStack::new(&registry, ITEM_STONE, 1),
        Vec3::new(8.5, 41.15, 8.5),
        Vec3::ZERO,
    )];
    for _ in 0..20 {
        update_drops(&mut drops, &lake, far, &mut inventory, &registry, 0.05);
    }
    assert!((drops[0].pos.x - 8.5).abs() < 0.01, "lago moveu item: {:?}", drops[0].pos);

    // Parede no fim do canal segura o item (não atravessa).
    let mut walled = canal_correnteza();
    walled.set_block_quiet(IVec3::new(16, 41, 8), STONE);
    walled.set_block_quiet(IVec3::new(16, 42, 8), STONE);
    let mut drops = vec![DroppedItem::new(
        ItemStack::new(&registry, ITEM_STONE, 1),
        Vec3::new(14.5, 41.15, 8.5),
        Vec3::ZERO,
    )];
    for _ in 0..60 {
        update_drops(&mut drops, &walled, far, &mut inventory, &registry, 0.05);
    }
    assert!(drops[0].pos.x > 14.5, "item não andou até a parede: {:?}", drops[0].pos);
    assert!(drops[0].pos.x < 15.9, "item atravessou a parede: {:?}", drops[0].pos);

    // Orbe de XP também é transportado; no lago, não.
    let mut orbs = vec![XpOrb { vel: Vec3::ZERO, ..XpOrb::new(5, Vec3::new(10.5, 41.15, 8.5)) }];
    for _ in 0..20 {
        update_xp_orbs(&mut orbs, &world, far, 0.05);
    }
    assert!(orbs[0].pos.x > 11.0, "orbe não transportado: {:?}", orbs[0].pos);
    let mut orbs = vec![XpOrb { vel: Vec3::ZERO, ..XpOrb::new(5, Vec3::new(8.5, 41.15, 8.5)) }];
    for _ in 0..20 {
        update_xp_orbs(&mut orbs, &lake, far, 0.05);
    }
    assert!((orbs[0].pos.x - 8.5).abs() < 0.01, "lago moveu orbe: {:?}", orbs[0].pos);
}

#[test]
fn lago_uniforme_na_borda_nao_gera_corrente_para_chunk_ausente() {
    // Só o chunk 0 residente: lago de fontes até x=15, vizinho +X ausente.
    let mut world = World::new(7);
    for x in 0..16 {
        for z in 0..16 {
            world.set_block_quiet(IVec3::new(x, 40, z), STONE);
            world.set_block_quiet(IVec3::new(x, 41, z), WATER);
        }
    }
    assert!(!world.is_resident(IVec3::new(16, 41, 8)), "chunk vizinho ausente");
    assert_eq!(
        flow_push(&world, Vec3::new(15.5, 41.1, 8.5)),
        Vec3::ZERO,
        "chunk ausente não pode virar corrente"
    );
}

#[test]
fn encosta_doador_caindo_assentado_sustenta_sem_oscilar_e_seca_sem_fonte() {
    // Reprodução sintética da oscilação da encosta (seed do David,
    // alvo com vizinho caindo assentado a oeste, fluxo embaixo e
    // nível 2 ao sul): o sustento ignorava o doador caindo porque
    // o ALVO não estava assentado, o alvo enfraquecia 1→2 e o
    // doador reescrevia 2→1 no mesmo tick, para sempre.
    let mut world = flat_world();
    // Abaixo do alvo: fluxo nível 1 sustentado por fonte a leste,
    // em vez de sólido/fonte (alvo não assentado).
    world.set_block_quiet(IVec3::new(1, 39, 0), STONE);
    world.set_block_quiet(IVec3::new(2, 39, 0), STONE);
    world.set_block_quiet(IVec3::new(1, 40, 0), fluid_block(FluidKind::Water, 1, false));
    world.set_block_quiet(IVec3::new(2, 40, 0), WATER);
    // Doador caindo assentado sobre o chão, fonte acima dele.
    world.set_block_quiet(IVec3::new(0, 41, 0), fluid_block(FluidKind::Water, 1, true));
    world.set_block_quiet(IVec3::new(0, 42, 0), WATER);
    // Alvo nível 1 e vizinho nível 2 ao sul, como na encosta.
    let alvo = IVec3::new(1, 41, 0);
    world.set_block_quiet(alvo, fluid_block(FluidKind::Water, 1, false));
    world.set_block_quiet(IVec3::new(1, 41, 1), fluid_block(FluidKind::Water, 2, false));
    let mut fluids = FluidSystem::new();
    for p in [
        IVec3::new(0, 42, 0),
        IVec3::new(0, 41, 0),
        alvo,
        IVec3::new(1, 41, 1),
        IVec3::new(1, 40, 0),
        IVec3::new(2, 40, 0),
    ] {
        fluids.notify(p);
    }
    let mut escritas = 0usize;
    for _ in 0..200 {
        escritas += fluids.tick(&mut world, 0.05).len();
    }
    assert_eq!(level(&world, alvo), Some(1), "alvo estável no nível 1");
    assert_eq!(fluids.pending(), 0, "fila drenou, sem oscilação");
    assert!(escritas < 600, "escritas limitadas, sem reescrita eterna: {escritas}");
    // Recolher as fontes seca tudo, sem resíduo nem fila.
    for p in [IVec3::new(0, 42, 0), IVec3::new(2, 40, 0)] {
        world.set_block(p, AIR);
        fluids.notify(p);
    }
    run(&mut world, &mut fluids, 200);
    assert_eq!(fluids.pending(), 0, "fila zerada após secar");
    for x in -4..6 {
        for y in 40..=43 {
            for z in -4..6 {
                assert!(
                    !is_water(world.get_block(IVec3::new(x, y, z))),
                    "resíduo em ({x},{y},{z})"
                );
            }
        }
    }
}

#[test]
fn coluna_caindo_no_ar_nao_sustenta_nivel_fantasma_ao_lado() {
    // Inverso do caso acima: doador caindo no meio da coluna (sem
    // assentamento embaixo dele) não espalha de lado, então também
    // não sustenta o nível 1 pré-existente na saliência ao lado.
    let mut world = flat_world();
    world.set_block_quiet(IVec3::new(0, 44, 0), WATER);
    for y in 41..=43 {
        world.set_block_quiet(IVec3::new(0, y, 0), fluid_block(FluidKind::Water, 1, true));
    }
    // Saliência de pedra com nível 1 ao lado do meio da coluna.
    world.set_block_quiet(IVec3::new(1, 42, 0), STONE);
    let fantasma = IVec3::new(1, 43, 0);
    world.set_block_quiet(fantasma, fluid_block(FluidKind::Water, 1, false));
    let mut fluids = FluidSystem::new();
    for y in 41..=44 {
        fluids.notify(IVec3::new(0, y, 0));
    }
    fluids.notify(fantasma);
    run(&mut world, &mut fluids, 100);
    assert!(!is_water(world.get_block(fantasma)), "nível fantasma secou");
    // A coluna e o restart no pé continuam vivos.
    assert!(is_water(world.get_block(IVec3::new(0, 41, 0))), "coluna viva");
    assert_eq!(level(&world, IVec3::new(1, 41, 0)), Some(1), "restart no pé");
    assert_eq!(fluids.pending(), 0, "fila drenou");
}

#[test]
fn escada_de_encosta_converge_e_seca_sem_residuo() {
    // Encosta em degraus: cada queda reinicia o nível 1 (vanilla),
    // a frente desce a escada inteira, mas com a fonte presente o
    // estado converge (fila drena) e, recolhida a fonte, seca tudo
    // sem resíduo — sem oscilação nem fila persistente.
    let mut world = World::new(7);
    // Degraus descendo para +X: platô de 4 de largura, cai 1.
    for x in -8..56 {
        let top = 46 - (x.clamp(0, 24) / 4);
        for z in -8..8 {
            world.set_block_quiet(IVec3::new(x, 37, z), STONE);
            for y in 38..=top {
                world.set_block_quiet(IVec3::new(x, y, z), STONE);
            }
        }
    }
    let mut fluids = FluidSystem::new();
    let source = IVec3::new(0, 47, 0);
    world.set_block(source, WATER);
    fluids.notify(source);
    let mut escritas = 0usize;
    for _ in 0..600 {
        escritas += fluids.tick(&mut world, 0.05).len();
    }
    assert_eq!(fluids.pending(), 0, "convergiu com fonte na escada");
    assert!(escritas < 5000, "escritas limitadas: {escritas}");
    world.set_block(source, AIR);
    fluids.notify(source);
    for _ in 0..600 {
        fluids.tick(&mut world, 0.05);
    }
    assert_eq!(fluids.pending(), 0, "fila zerada após recolher");
    for x in -8..56 {
        for y in 38..=48 {
            for z in -8..8 {
                assert!(
                    !is_water(world.get_block(IVec3::new(x, y, z))),
                    "resíduo em ({x},{y},{z})"
                );
            }
        }
    }
}

#[test]
fn relight_orcado_fora_do_tick_sem_escurecer_e_igual_ao_sincrono() {
    // Dois mundos idênticos: um drena o relight orçado unidade a
    // unidade, o outro religa tudo de uma vez (caminho antigo).
    // O resultado final tem que ser idêntico célula a célula, e a
    // fase 1 (rascunho) não pode escurecer a luz visível.
    let build = || {
        let mut world = flat_world();
        // flat_world escreve quiet: religa a base para os dois
        // mundos partirem da luz correta em todo chunk.
        let base: Vec<ChunkPos> = (-2..=2)
            .flat_map(|x| (-2..=2).map(move |z| ChunkPos::new(x, z)))
            .collect();
        world.relight_positions(&base);
        let mut fluids = FluidSystem::new();
        let source = IVec3::new(15, 41, 8); // borda de chunk
        world.set_block(source, WATER);
        fluids.notify(source);
        run(&mut world, &mut fluids, 120);
        (world, fluids)
    };
    let (mut orcado, mut fluids) = build();
    let (mut sincrono, _f) = build();
    assert!(fluids.light_backlog() > 0, "tick não religou síncrono");
    let antes: Vec<(u8, u8)> = (0..32)
        .flat_map(|x| (38..45).map(move |y| (x, y)))
        .map(|(x, y)| orcado.get_light(IVec3::new(x, y, 8)))
        .collect();
    // Uma unidade = fase 1 de um chunk: luz visível intacta.
    fluids.process_light_units(&mut orcado, None, 1);
    let depois_fase1: Vec<(u8, u8)> = (0..32)
        .flat_map(|x| (38..45).map(move |y| (x, y)))
        .map(|(x, y)| orcado.get_light(IVec3::new(x, y, 8)))
        .collect();
    assert_eq!(antes, depois_fase1, "fase 1 escureceu a tela");
    // Drena o resto unidade a unidade: backlog só desce.
    let mut anterior = fluids.light_backlog();
    while fluids.light_backlog() > 0 {
        fluids.process_light_units(&mut orcado, None, 1);
        assert!(fluids.light_backlog() < anterior, "backlog não drenou");
        anterior = fluids.light_backlog();
    }
    let positions: Vec<ChunkPos> = (-2..=2)
        .flat_map(|x| (-2..=2).map(move |z| ChunkPos::new(x, z)))
        .collect();
    sincrono.relight_positions(&positions);
    for x in -16..32 {
        for y in 38..48 {
            for z in -8..24 {
                assert_eq!(
                    orcado.get_light(IVec3::new(x, y, z)),
                    sincrono.get_light(IVec3::new(x, y, z)),
                    "luz diverge em ({x},{y},{z})"
                );
            }
        }
    }
}

#[test]
fn mudanca_so_de_nivel_nao_invalida_luz() {
    // Nível 2 -> 1 é a mesma classe luminosa: nenhum relight.
    let mut world = flat_world();
    let mut fluids = FluidSystem::new();
    world.set_block(IVec3::new(8, 41, 8), WATER);
    let cell = IVec3::new(9, 41, 8);
    world.set_block_quiet(cell, fluid_block(FluidKind::Water, 2, false));
    fluids.notify(cell);
    run(&mut world, &mut fluids, 2);
    assert_eq!(level(&world, cell), Some(1));
    assert_eq!(fluids.light_backlog(), 0, "nível não religa");
}

#[test]
#[ignore = "medição manual: cargo test --release -- --ignored --nocapture"]
fn medicao_backlog_relight_encosta() {
    // Encosta da regressão anterior: mede backlog gerado, custo por
    // chamada orçada (process_light) e frames para drenar.
    let mut world = World::new(7);
    for x in -8..56 {
        let top = 46 - (x.clamp(0, 24) / 4);
        for z in -8..8 {
            world.set_block_quiet(IVec3::new(x, 37, z), STONE);
            for y in 38..=top {
                world.set_block_quiet(IVec3::new(x, y, z), STONE);
            }
        }
    }
    let mut fluids = FluidSystem::new();
    let source = IVec3::new(0, 47, 0);
    world.set_block(source, WATER);
    fluids.notify(source);
    let mut max_backlog = 0usize;
    let mut frames = 0usize;
    let mut worst_call_ms = 0.0f32;
    let mut total_light_ms = 0.0f32;
    for _ in 0..600 {
        fluids.tick(&mut world, 0.05);
        max_backlog = max_backlog.max(fluids.light_backlog());
        // 3 frames por tick de jogo (60 fps): drena como a casca.
        for _ in 0..3 {
            let t = std::time::Instant::now();
            fluids.process_light(&mut world, Some(ChunkPos::new(0, 0)));
            let ms = t.elapsed().as_secs_f32() * 1000.0;
            worst_call_ms = worst_call_ms.max(ms);
            total_light_ms += ms;
            frames += 1;
        }
    }
    println!(
        "encosta: backlog_max={max_backlog} unidades, pior chamada={worst_call_ms:.2} ms, \
         luz total={total_light_ms:.1} ms em {frames} frames, backlog final={}",
        fluids.light_backlog()
    );
    assert_eq!(fluids.light_backlog(), 0, "backlog drenou");
}

#[test]
fn fila_de_luz_nao_reaplica_rascunho_apos_edicao_ou_reentrada() {
    use jogo_voxel::block::GLOWSTONE;

    for recarregar in [false, true] {
        let mut world = World::new(7);
        for x in 0..32 {
            for z in 0..16 {
                world.set_block_quiet(IVec3::new(x, 40, z), STONE);
            }
        }
        let emissor = IVec3::new(15, 41, 8);
        let vizinho = IVec3::new(16, 41, 8);
        let fonte = IVec3::new(4, 41, 8);
        world.set_block(emissor, GLOWSTONE);
        world.set_block(fonte, WATER);
        let mut fluids = FluidSystem::new();
        fluids.notify(fonte);
        run(&mut world, &mut fluids, 1);
        let chunk = ChunkPos::new(0, 0);
        let closure=cfg!(feature="qa-light-boundary-closure")
            && std::env::var("TECHCRAFT_QA_LIGHT_CLOSURE").as_deref()==Ok("1");
        // O legado conta duas fases por chunk. O fechamento conta
        // pendências reais de ponto fixo, portanto interrompa a primeira
        // unidade em ambos os caminhos sem supor a mesma unidade.
        if closure {
            assert!(fluids.light_backlog()>0);
            assert!(fluids.process_light_units(&mut world, Some(chunk), 1).is_empty());
        } else {
            assert_eq!(fluids.light_backlog(), 4);
            assert!(fluids.process_light_units(&mut world, Some(chunk), 2).is_empty());
        }
        assert_eq!(world.get_light(vizinho).1, 14);
        if recarregar {
            let mut anterior = world.remove_chunk(chunk).unwrap();
            anterior.set(15, 41, 8, AIR);
            world.insert_chunk(anterior);
        } else {
            world.set_block(emissor, AIR);
        }
        assert_eq!(world.get_light(vizinho).1, 0);
        let mut notificacoes = Vec::new();
        // Duas regiões, no máximo 15 níveis que podem cruzar a
        // fronteira; mais duas publicações de rascunho. O teto antigo
        // de 8 unidades chunk-fase permanece EXATAMENTE no legado.
        let max_units=if closure{32}else{8};
        let mut units=0;
        for _ in 0..max_units {
            units+=1;
            notificacoes.extend(fluids.process_light_units(&mut world, Some(chunk), 1));
            assert_eq!(world.get_light(vizinho).1, 0, "rascunho voltou a acender");
            if fluids.light_backlog() == 0 {
                break;
            }
        }
        assert_eq!(fluids.light_backlog(), 0);
        assert_eq!(notificacoes.len(), 2);
        println!("LIGHT_NON_MESH_CONTRACT closure={closure} reload={recarregar} units={units}/{max_units} notified={} before=14 after=0",notificacoes.len());
        assert!(notificacoes.contains(&chunk) && notificacoes.contains(&chunk.offset(1, 0)));
    }
}
