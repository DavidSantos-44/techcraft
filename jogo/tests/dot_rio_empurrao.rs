use jogo_voxel::{
    block::{AIR, STONE, WATER},
    chunk::{ChunkPos, WORLD_HEIGHT},
    fluid::flow_push,
    generation::{generate_chunk, SEA_LEVEL},
    math::{IVec3, Vec3},
    world::World,
};
const DIR: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];
#[test]
fn rio_real_empurra_a_jusante_sem_empurrar_em_paredes() {
    let seed = 10972397103727567392;
    let cp = ChunkPos::from_world(-3592, -753);
    let mut w = World::new(seed);
    let ps = (0..25)
        .map(|i| cp.offset(i % 5 - 2, i / 5 - 2))
        .collect::<Vec<_>>();
    w.insert_chunks_batch(ps.iter().map(|&p| generate_chunk(seed, p)).collect());
    let (mut seen, mut moving) = (0, 0);
    let mut sample = None;
    for &p in &ps {
        let c = w.chunk(p).unwrap();
        let (ox, oz) = p.origin();
        for z in 0..16 {
            for x in 0..16 {
                for y in SEA_LEVEL + 1..WORLD_HEIGHT {
                    let code = c.river_surface_current(x, y, z);
                    if code == 0 || c.get(x, y, z) != WATER {
                        continue;
                    }
                    let (dx, dz) = DIR[(code - 1) as usize];
                    let (x, z) = (ox + x, oz + z);
                    let pos = Vec3::new(x as f32 + 0.5, y as f32 + 0.1, z as f32 + 0.5);
                    let force = flow_push(&w, pos);
                    seen += 1;
                    assert!(force.x * dx as f32 + force.z * dz as f32 >= 0.0);
                    assert!(force.length() <= 1.101);
                    if force.length() > 0.0 {
                        moving += 1;
                        sample = Some((x, y, z, pos, dx, dz));
                    }
                }
            }
        }
    }
    eprintln!("{moving}/{seen} células com corrente real a jusante");
    assert!(seen > 128 && moving > 128);
    let (x, y, z, pos, dx, dz) = sample.unwrap();
    let mut player = jogo_voxel::physics::Player::new(pos);
    player.update(&w, Vec3::ZERO, false, false, 0.05);
    let move_player = player.pos - pos;
    assert!(move_player.x * dx as f32 + move_player.z * dz as f32 > 0.01);
    use jogo_voxel::{
        drops::{update_drops, DroppedItem},
        item::{Inventory, ItemRegistry, ItemStack, ITEM_STONE},
    };
    let r = ItemRegistry::new();
    // O corpo de um drop tem raio 0,15: não comece enterrado no leito.
    let drop_start = pos + Vec3::new(0., 0.10, 0.);
    let mut drops = vec![DroppedItem::new(
        ItemStack::new(&r, ITEM_STONE, 1),
        drop_start,
        Vec3::ZERO,
    )];
    update_drops(
        &mut drops,
        &w,
        Vec3::new(0., 250., 0.),
        &mut Inventory::new(),
        &r,
        0.05,
    );
    let move_drop = drops[0].pos - drop_start;
    assert!(move_drop.x * dx as f32 + move_drop.z * dz as f32 > 0.01);
    eprintln!(
        "um passo de 50 ms: jogador {:?}, item {:?}",
        move_player, move_drop
    );
    if dx != 0 {
        w.set_block(IVec3::new(x + dx, y, z), STONE);
    }
    if dz != 0 {
        w.set_block(IVec3::new(x, y, z + dz), STONE);
    }
    assert_eq!(flow_push(&w, pos), Vec3::ZERO);
    let p = IVec3::new(x, y, z);
    w.set_block(p, AIR);
    w.set_block(p, WATER);
    let cp = ChunkPos::from_world(x, z);
    assert_eq!(
        w.chunk(cp)
            .unwrap()
            .river_surface_current(x.rem_euclid(16), y, z.rem_euclid(16)),
        0
    );
}
