//! Dois mundos descartáveis para a escuta do balde. Nenhum asset necessário.
use jogo_voxel::{
    audio::Sound,
    block::{cauldron_level, AIR, CAULDRON, GLOWSTONE, GOLD_BLOCK, IRON_BLOCK, LAVA, STONE, WATER, FluidKind},
    bucket::{source_in_sight, use_selected, BucketAction},
    chunk::ChunkPos, dimension::Dimension, generation::generate_chunk_for,
    item::{ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_LAVA_BUCKET, ITEM_WATER_BUCKET},
    math::{IVec3, Vec3}, raycast::raycast,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry, survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

const SEED: u64 = 20261215;
const Y: i32 = 149;
const SPAWN: Vec3 = Vec3::new(8.5, Y as f32, 11.5);
const WATER_STATION: IVec3 = IVec3::new(4, Y, 7);
const STONE_STATION: IVec3 = IVec3::new(8, Y, 7);
const LAVA_STATION: IVec3 = IVec3::new(12, Y, 7);
const DRY_NETHER: IVec3 = IVec3::new(5, Y, 7);
const POT_NETHER: IVec3 = IVec3::new(10, Y, 7);
const MODE: GameMode = GameMode::Survival;

fn room(dim: Dimension) -> World {
    let c = ChunkPos::from_world(8, 8);
    let mut w = World::new_dimension(SEED, dim);
    w.insert_chunk(generate_chunk_for(dim, SEED, c));
    for x in 1..=14 { for z in 3..=14 { for y in (Y - 2)..=(Y + 5) {
        let border = x == 1 || x == 14 || z == 3 || z == 14;
        let id = if border || y < Y || y == Y + 5 { STONE } else { AIR };
        w.set_block_quiet(IVec3::new(x,y,z), id);
    } } }
    for x in [4,8,12] {
        for z in [6,11] {
            w.set_block_quiet(IVec3::new(x,Y+4,z), GLOWSTONE);
        }
    }
    let basins = match dim {
        Dimension::Infernal => [(DRY_NETHER, IRON_BLOCK, AIR), (POT_NETHER, GOLD_BLOCK, CAULDRON)],
        _ => [(WATER_STATION, IRON_BLOCK, WATER), (LAVA_STATION, GOLD_BLOCK, LAVA)],
    };
    for (p, material, fill) in basins {
        for (dx,dz) in [(0,-1),(-1,0),(1,0),(0,1)] {
            w.set_block_quiet(IVec3::new(p.x+dx,p.y,p.z+dz), material);
        }
        w.set_block_quiet(IVec3::new(p.x,p.y-1,p.z), material);
        w.set_block_quiet(p,fill);
    }
    if dim == Dimension::Overworld { w.set_block_quiet(STONE_STATION,STONE); }
    w.relight_positions(&[c]);
    w
}

// Simula a mira na bacia em cima da borda, sem mover o jogador salvo.
fn aim(p: IVec3, liquid: bool) -> (Vec3, Vec3) {
    let eye = Vec3::new(p.x as f32+0.5,p.y as f32+2.62,p.z as f32+1.60);
    let y = p.y as f32 + if liquid { 0.65 } else { -0.05 };
    (eye, (Vec3::new(p.x as f32+0.5,y,p.z as f32+0.5)-eye).normalized())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_sons_balde <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let reg = ItemRegistry::new();
    for (dim,name,items) in [
        (Dimension::Overworld,"QA som do balde 1 - agua e lava",[ITEM_BUCKET,ITEM_BUCKET]),
        (Dimension::Infernal,"QA som do balde 2 - Nether",[ITEM_WATER_BUCKET,ITEM_WATER_BUCKET]),
    ] {
        let mut state = SurvivalState::new();
        for (i,item) in items.into_iter().enumerate() {
            state.inventory.slots[i] = Some(ItemStack::new(&reg,item,1));
        }
        let entry = create_world_entry(&out.join("mundos"),name,SEED,MODE.name())?;
        save_game(&room(dim), &PlayerSave::new(SPAWN,0.0,-0.29,SPAWN,state), &HashMap::new(), &entry.save_path)?;
        // Teste de reabertura sem gravar alterações na cena distribuída.
        let mut opened = load_game(&entry.save_path)?;
        let mut inv = opened.player.take().ok_or("faltou jogador")?.survival.inventory;
        assert_eq!(opened.world.dimension,dim);
        assert_eq!(inv.held().unwrap().item,items[0]);
        if dim == Dimension::Overworld {
            for (i,(p,kind,filled)) in [
                (WATER_STATION,FluidKind::Water,ITEM_WATER_BUCKET),
                (LAVA_STATION,FluidKind::Lava,ITEM_LAVA_BUCKET),
            ].into_iter().enumerate() {
                inv.set_selected(i);
                let (eye,dir) = aim(STONE_STATION,true);
                assert_eq!(raycast(&opened.world,eye,dir,5.).unwrap().block,STONE_STATION);
                assert!(source_in_sight(&opened.world,eye,dir).is_none());
                assert!(use_selected(&mut opened.world,&mut inv,&reg,MODE,BucketAction::Collect(STONE_STATION)).is_none());
                let (eye,dir) = aim(p,true);
                assert_eq!(source_in_sight(&opened.world,eye,dir).map(|s| (s.pos,s.kind)),Some((p,kind)));
                let got = use_selected(&mut opened.world,&mut inv,&reg,MODE,BucketAction::Collect(p)).ok_or("falhou ao recolher")?;
                assert_eq!(got.sound,Some((Sound::BucketFill(kind),p)));
                assert_eq!(inv.held().unwrap().item,filled);
                let (eye,dir) = aim(p,false);
                assert_eq!(raycast(&opened.world,eye,dir,5.).unwrap().place_pos(),p);
                let sent = use_selected(&mut opened.world,&mut inv,&reg,MODE,BucketAction::Pour(p)).ok_or("falhou ao devolver")?;
                assert_eq!(sent.sound,Some((Sound::BucketEmpty(kind),p)));
                assert_eq!(inv.held().unwrap().item,ITEM_BUCKET);
            }
        } else {
            let (eye,dir) = aim(DRY_NETHER,false);
            assert_eq!(raycast(&opened.world,eye,dir,5.).unwrap().place_pos(),DRY_NETHER);
            let got = use_selected(&mut opened.world,&mut inv,&reg,MODE,BucketAction::Pour(DRY_NETHER)).ok_or("falhou evaporação")?;
            assert_eq!(got.sound,Some((Sound::WaterEvaporate,DRY_NETHER)));
            assert_eq!(got.changed,None);
            assert_eq!(opened.world.get_block(DRY_NETHER),AIR);
            inv.set_selected(1);
            let (eye,dir) = aim(POT_NETHER,true);
            assert_eq!(raycast(&opened.world,eye,dir,5.).unwrap().block,POT_NETHER);
            let got = use_selected(&mut opened.world,&mut inv,&reg,MODE,BucketAction::Pour(POT_NETHER)).ok_or("faltou água no caldeirão")?;
            assert_eq!(got.sound,Some((Sound::BucketEmpty(FluidKind::Water),POT_NETHER)));
            assert_eq!(cauldron_level(opened.world.get_block(POT_NETHER)),Some(3));
            let got = use_selected(&mut opened.world,&mut inv,&reg,MODE,BucketAction::Collect(POT_NETHER)).ok_or("falhou recolher caldeirão")?;
            assert_eq!(got.sound,Some((Sound::BucketFill(FluidKind::Water),POT_NETHER)));
        }
        println!("PASSOU {} – reabriu e conferiu os eventos via mira e transação",name);
    }
    Ok(())
}
