//! Uma cena original e isolada, sem ler a pasta de mundos do jogador.
use jogo_voxel::{
    block::{AIR, OAK_FENCE, PLANKS},
    breeding::{advance, feed, COURTSHIP_TICKS},
    chunk::ChunkPos,
    farm_save::{restore, snapshot, FarmRecord},
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_WHEAT},
    math::{IVec3, Vec3},
    mobs::{nearest_mob_hit, MobKind},
    physics::Player,
    raycast::raycast,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let target = PathBuf::from(args.next().ok_or("use dot_qa_criacao <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&target)?;
    let seed = 20261212;
    let cp = ChunkPos::from_world(8, 8);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, cp));
    let y = (3..=11)
        .flat_map(|z| (3..=11).map(move |x| (x,z)))
        .map(|(x,z)| world.surface_height(x,z))
        .max().ok_or("sem chão")? + 2;
    for z in 3..=11 {
        for x in 3..=11 {
            world.set_block_quiet(IVec3::new(x,y,z),PLANKS);
            let on_edge = x == 3 || x == 11 || z == 3 || z == 11;
            world.set_block_quiet(IVec3::new(x,y+1,z),if on_edge { OAK_FENCE } else { AIR });
            world.set_block_quiet(IVec3::new(x,y+2,z),AIR);
            world.set_block_quiet(IVec3::new(x,y+3,z),AIR);
        }
    }
    // Parede ao redor dos dois juntos: há espaço para eles se mexerem
    // mas não para saírem do raio de 2 blocos durante os 3 s.
    for (x,z) in [(7,6),(9,6),(7,7),(9,7),(7,8),(9,8)] {
        world.set_block_quiet(IVec3::new(x,y+1,z),PLANKS);
        world.set_block_quiet(IVec3::new(x,y+2,z),PLANKS);
    }
    world.set_block_quiet(IVec3::new(8,y+1,8),OAK_FENCE);
    world.set_block_quiet(IVec3::new(8,y+1,5),OAK_FENCE);
    world.relight_positions(&[cp]);
    let a = FarmRecord {
        id: (1 << 63) | 1, kind: MobKind::Sheep,
        pos: Vec3::new(8.5,(y+1) as f32,6.25), yaw: 0.0,
        health: 8.0, juvenile_ticks: 0, cooldown_ticks: 0, sheared: false, wool_color: jogo_voxel::dye_palette::DyeColor::White, egg_seconds_left: None,
        extra: None,
    };
    let b = FarmRecord { id:a.id+2, pos: Vec3::new(8.5,a.pos.y,7.65), ..a };
    // Focinho do animal da frente visível acima da cerca.
    let mut player = Player::new(Vec3::new(8.5, a.pos.y, 9.55));
    player.pitch = -0.28;
    let mut state = SurvivalState::new();
    state.mode = GameMode::Survival;
    let items = ItemRegistry::new();
    state.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_WHEAT, 8));
    let data = PlayerSave::new(player.pos, player.yaw, player.pitch, player.pos, state.clone());
    world.set_farm_records(&[a,b]).map_err(|e| format!("curral: {e:?}"))?;
    let entry = create_world_entry(&target.join("mundos"),"QA criação de ovelhas",seed,GameMode::Survival.name())?;
    save_game(&world,&data,&HashMap::new(),&entry.save_path)?;
    let mut back = load_game(&entry.save_path)?;
    let mut mobs = Vec::new();
    restore(&mut mobs,&back.world.farm_records(),0);
    assert_eq!(mobs.len(),2);
    // Ensaiar o mesmo alcance de interação, de dentro do curral.
    for i in 0..mobs.len() {
        let tester = Player::new(Vec3::new(8.5,a.pos.y,if i==0 {4.45} else {9.55}));
        let aim = (mobs[i].pos + Vec3::new(0.,1.05,0.) - tester.eye()).normalized();
        let (index,dist) = nearest_mob_hit(&mobs,tester.eye(),aim,4.).ok_or("alvo fora do alcance")?;
        assert_eq!(index,i);
        assert!(raycast(&back.world,tester.eye(),aim,6.).is_none_or(|hit| hit.distance >= dist));
        assert!(feed(&mut mobs[index],ITEM_WHEAT,0));
        state.inventory.consume_from(0,1);
    }
    assert_eq!(state.inventory.slots[0].unwrap().count,6);
    for tick in 1..=COURTSHIP_TICKS {
        assert!(advance(&mut mobs,&back.world,tick,true));
    }
    assert_eq!(mobs.len(),3);
    assert!(mobs[2].is_juvenile());
    assert_eq!(mobs[2].death_loot_with(None,&items,true),(Vec::new(),0));
    let saved = snapshot(&mobs,COURTSHIP_TICKS);
    back.world.set_farm_records(&saved).map_err(|e| format!("curral: {e:?}"))?;
    let check = jogo_voxel::save::game_from_bytes(&jogo_voxel::save::world_to_bytes(&back.world))?;
    let mut reopened = Vec::new();
    restore(&mut reopened,&check.world.farm_records(),0);
    assert_eq!(snapshot(&reopened,0),saved);
    println!("QA criação de ovelhas, seed {seed}, X8.5 Y{:.1} Z9.55: 2 alimentos, 1 filhote, reabertura confirma 3/3 animais.",a.pos.y-64.0);
    Ok(())
}
