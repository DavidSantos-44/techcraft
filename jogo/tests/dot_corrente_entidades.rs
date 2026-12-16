use jogo_voxel::{
    block::{AIR, WATER},
    chunk::ChunkPos,
    drops::{update_drops, DroppedItem},
    fluid::flow_push,
    generation::generate_chunk,
    item::{Inventory, ItemRegistry, ItemStack, ITEM_STONE},
    math::{IVec3, Vec3},
    physics::Player,
    world::World,
};

#[test]
fn corrente_natural_nivel_uniforme_empurra_so_enquanto_proveniencia_existe() {
    let seed = 10972397103727567392;
    let c = ChunkPos::from_world(-3592, -753);
    let mut w = World::new(seed);
    w.insert_chunks_batch(
        (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| c.offset(dx, dz)))
            .map(|p| generate_chunk(seed, p))
            .collect(),
    );
    let (mut straight, mut bent) = (0, 0);
    let items = ItemRegistry::new();
    for cp in [c, c.offset(-1, 0), c.offset(0, -1)] {
        let (ox, oz) = cp.origin();
        for z in 0..16 {
            for x in 0..16 {
                for y in 64..200 {
                    let block = IVec3::new(ox + x, y, oz + z);
                    if w.get_block(block) != WATER {
                        continue;
                    }
                    let code = w.chunk(cp).unwrap().river_surface_current(x, y, z);
                    if code == 0 {
                        continue;
                    }
                    let p = Vec3::new(block.x as f32 + 0.5, y as f32, block.z as f32 + 0.5);
                    let marked = flow_push(&w, p);
                    if marked == Vec3::ZERO {
                        continue;
                    }
                    let actor = |w: &World| {
                        let mut p1 = Player::new(p);
                        p1.update(w, Vec3::ZERO, false, false, 0.05);
                        (p1.pos - p).dot(marked.normalized())
                    };
                    let dropped = |w: &World| {
                        let start = p + Vec3::new(0., 0.35, 0.);
                        let stack = ItemStack::new(&items, ITEM_STONE, 1);
                        let mut drops = vec![DroppedItem::new(stack, start, Vec3::ZERO)];
                        update_drops(
                            &mut drops,
                            w,
                            p + Vec3::new(0., 10., 0.),
                            &mut Inventory::new(),
                            &items,
                            0.05,
                        );
                        (drops[0].pos - start).dot(marked.normalized())
                    };
                    let actor_natural = actor(&w);
                    let drop_natural = dropped(&w);
                    w.set_block_quiet(block, AIR);
                    w.set_block_quiet(block, WATER);
                    let replaced = flow_push(&w, p);
                    if replaced != Vec3::ZERO {
                        continue;
                    }
                    let (dx, dz) = match code {
                        1 => (1., 0.),
                        2 => (1., 1.),
                        3 => (0., 1.),
                        4 => (-1., 1.),
                        5 => (-1., 0.),
                        6 => (-1., -1.),
                        7 => (0., -1.),
                        8 => (1., -1.),
                        _ => unreachable!(),
                    };
                    let expected = Vec3::new(dx, 0., dz).normalized() * 1.8;
                    if (marked - expected).length() < 0.0001 {
                        straight += 1;
                    } else {
                        // Quando o rumo cru encontra a margem, a direção
                        // física só pode dobrar por uma face realmente
                        // molhada com continuação a jusante.
                        let d = marked.normalized();
                        let face = IVec3::new(d.x.round() as i32,0,d.z.round() as i32);
                        assert_eq!(face.x.abs()+face.z.abs(),1,"contorno não cardinal em {block:?}");
                        assert!((marked.length()-1.8).abs()<0.0001);
                        assert!(d.dot(expected)>=-0.0001,"contorno aponta a montante");
                        let forward = IVec3::new(if face.x == 0 {dx as i32}else{0},0,
                            if face.z == 0 {dz as i32}else{0});
                        assert_ne!(forward,IVec3::new(0,0,0));
                        assert_eq!(w.get_block(block+face),WATER);
                        assert_eq!(w.get_block(block+face+forward),WATER);
                        bent += 1;
                    }
                    assert!(
                        actor_natural > 0.04 && drop_natural > 0.04,
                        "jogador e item devem andar com a corrente"
                    );
                    assert!(actor(&w).abs() < 0.0001 && dropped(&w).abs() < 0.0001);
                    assert_eq!(w.chunk(cp).unwrap().river_surface_current(x, y, z), 0);

                }
            }
        }
    }
    assert!(
        straight > 0 && bent > 0,
        "recorte deve conter água uniforme com corrente real"
    );
    println!(
        "{straight} retas e {bent} curvas empurraram jogador e item; balde não herdou."
    );
}
