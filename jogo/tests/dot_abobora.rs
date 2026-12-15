use jogo_voxel::{
    block::{self,AIR,DIRT,FARMLAND,GRASS,MELON_STEM_0,PUMPKIN,PUMPKIN_STEM_0},
    chunk::ChunkPos, crafting::{recipes,CraftingGrid},
    farming::{apply_bone_meal,plant_crop,pumpkin_fruit_target,random_tick,FarmRng,BoneMealResult},
    item::{ItemRegistry, ItemStack, ITEM_PUMPKIN,ITEM_PUMPKIN_SEEDS,ITEM_CARVED_PUMPKIN,ITEM_JACK_O_LANTERN,ITEM_TORCH,ITEM_SHEARS},
    math::{IVec3,Vec3}, meshing::{ChunkSnapshot,mesh_snapshot_sections},
    pumpkin::{block_for_face,carve,face,front_tile},
    save::{world_to_bytes,game_from_bytes},
    survival::{block_drops,GameMode,SurvivalState}, world::World,
};
const P:IVec3=IVec3::new(8,130,8);
const DIRS:[IVec3;4]=[IVec3::new(1,0,0),IVec3::new(-1,0,0),IVec3::new(0,0,1),IVec3::new(0,0,-1)];
const DOWN:IVec3=IVec3::new(0,-1,0);
fn patch()->World {
    let mut w=World::new(7);
    w.set_block(P+DOWN,FARMLAND);
    for d in DIRS {w.set_block(P+d+DOWN,GRASS);}
    w
}
fn fruit(w:&World)->Vec<IVec3>{DIRS.iter().copied().map(|d|P+d).filter(|&p|w.get_block(p)==PUMPKIN).collect()}
fn face_north(pos:IVec3)->(IVec3,IVec3,Vec3){(pos,IVec3::new(0,0,-1),Vec3::new(0.,0.,1.))}

#[test]
fn solo_real_adubo_sem_fruto_e_um_fruto_por_vez_com_rebrota() {
    let mut w=patch();
    let mut rng=FarmRng::new(7801);
    assert!(!plant_crop(&mut w,P+DIRS[0],ITEM_PUMPKIN_SEEDS));
    assert!(plant_crop(&mut w,P,ITEM_PUMPKIN_SEEDS));
    assert!(!plant_crop(&mut w,P,ITEM_PUMPKIN_SEEDS));
    assert_eq!(w.get_block(P),PUMPKIN_STEM_0);
    let mut adubos=0;
    while let BoneMealResult::Grew(edited)=apply_bone_meal(&mut w,P,&mut rng){
        adubos+=1; assert_eq!(edited,[P]); assert!(fruit(&w).is_empty());
        assert!(adubos<=3);
    }
    assert_eq!(block::crop_stage(w.get_block(P)),Some((PUMPKIN_STEM_0,3)));
    assert_eq!(apply_bone_meal(&mut w,P,&mut rng),BoneMealResult::Invalid);
    let first=(1..=256).find(|_|!random_tick(&mut w,P,4000,&mut rng).is_empty()).unwrap();
    assert_eq!(fruit(&w).len(),1);
    for i in 0..4 {assert!(pumpkin_fruit_target(&w,P,i).is_none());}
    for _ in 0..128 {assert!(random_tick(&mut w,P,4000,&mut rng).is_empty());}
    let old=fruit(&w)[0];
    let r=ItemRegistry::new();
    assert_eq!(block_drops(PUMPKIN,w.registry.get(PUMPKIN),old,None,&r,None,false),vec![ItemStack::new(&r,ITEM_PUMPKIN,1)]);
    w.set_block(old,AIR);
    let second=(1..=256).find(|_|!random_tick(&mut w,P,4000,&mut rng).is_empty()).unwrap();
    assert_eq!(fruit(&w).len(),1);
    println!("TechCraft: fruta após {} e {} chamadas (4.000 amostras aleatórias/chamada); limite 1.",first,second);
    w.set_block(P+DOWN,DIRT);
    w.set_block(fruit(&w)[0],AIR);
    assert!(random_tick(&mut w,P,100_000,&mut rng).is_empty());
    assert!(DIRS.iter().enumerate().all(|(i,_)|pumpkin_fruit_target(&w,P,i).is_none()));
}

#[test]
fn corte_uma_vez_desgaste_e_quatro_faces() {
    let r=ItemRegistry::new();
    let mut w=patch();
    let mut s=SurvivalState::new();
    let (p,n,d)=face_north(P);
    w.set_block(p,PUMPKIN);
    assert!(carve(&mut w,p,n,d,&mut s,&r).is_none());
    s.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_SHEARS,1));
    assert_eq!(carve(&mut w,p,n,d,&mut s,&r),Some(ItemStack::new(&r,ITEM_PUMPKIN_SEEDS,4)));
    assert_eq!(face(w.get_block(p)),Some((false,0)));
    assert_eq!(s.inventory.held().unwrap().durability,Some(237));
    assert!(carve(&mut w,p,n,d,&mut s,&r).is_none());
    assert_eq!(s.inventory.held().unwrap().durability,Some(237));
    s.mode=GameMode::Creative;
    for (normal,facing) in [(DIRS[0],2),(DIRS[1],3),(DIRS[2],1),(DIRS[3],0)] {
        w.set_block(p,PUMPKIN);
        assert!(carve(&mut w,p,normal,d,&mut s,&r).is_some());
        assert_eq!(face(w.get_block(p)),Some((false,facing)));
    }
    assert_eq!(s.inventory.held().unwrap().durability,Some(237));
}

#[test]
fn receitas_lanterna_emissao_face_na_malha_save_e_ids_legados() {
    let r=ItemRegistry::new();
    let mut grid=CraftingGrid::new(2,2);
    grid.cells[0]=Some(ItemStack::new(&r,ITEM_PUMPKIN,1));
    assert_eq!(grid.craft_once(&recipes(),&r),Some(ItemStack::new(&r,ITEM_PUMPKIN_SEEDS,4)));
    grid.cells[0]=Some(ItemStack::new(&r,ITEM_CARVED_PUMPKIN,1));
    grid.cells[2]=Some(ItemStack::new(&r,ITEM_TORCH,1));
    assert_eq!(grid.craft_once(&recipes(),&r),Some(ItemStack::new(&r,ITEM_JACK_O_LANTERN,1)));
    let mut w=patch();
    let cp=ChunkPos::from_world(P.x,P.z);
    for facing in 0..4 {
        let id=block_for_face(true,facing);
        w.set_block(P,id);
        assert_eq!(w.registry.get(id).emission,15);
        assert_eq!(w.get_light(P).1,15);
        let snap=ChunkSnapshot::capture_world(w.chunk(cp).unwrap(),&w,None);
        let meshes=mesh_snapshot_sections(&snap,&w.registry);
        let (dx,dz)=block::facing_offset(facing);
        let mut normals=vec![];
        for v in meshes.iter().flat_map(|m|m.vertices.iter()) {
            if v.tile==u32::from(jogo_voxel::texture::TILE_JACK_FACE) { normals.push(v.normal); }
        }
        assert_eq!(normals,vec![[dx as f32,0.,dz as f32];4]);
        assert_eq!(front_tile(id,1,1),None);
    }
    let bytes=world_to_bytes(&w);
    let loaded=game_from_bytes(&bytes).unwrap();
    assert_eq!(loaded.world.get_block(P),block_for_face(true,3));
    assert_eq!(world_to_bytes(&loaded.world),bytes);
    assert_eq!((MELON_STEM_0.0,PUMPKIN_STEM_0.0,PUMPKIN.0,ITEM_PUMPKIN_SEEDS.0,ITEM_JACK_O_LANTERN.0),(224,317,321,640,643));
    assert!(block::is_cross_plant(PUMPKIN_STEM_0) && !block::is_full_cube(PUMPKIN_STEM_0));
}

#[test]
fn abobora_natural_rara_em_solido_sem_cruzar_bioma(){
    use jogo_voxel::{biome::{biome_at,Biome},generation::generate_chunk};
    let mut found=None;
    'outer: for cz in (-30..=30).step_by(3){for cx in (-30..=30).step_by(3){
        let c=generate_chunk(7,ChunkPos::new(cx,cz));
        if let Some(i)=c.blocks().iter().position(|&b|b==PUMPKIN){
            let (ox,oz)=c.pos.origin();
            let (x,y,z)=((i%16) as i32,(i/256) as i32,((i/16)%16) as i32);
            assert_eq!(c.get(x,y-1,z),GRASS);
            assert!(matches!(biome_at(7,ox+x,oz+z),Biome::Plains|Biome::Savanna));
            assert!(!c.edited);
            assert_eq!(generate_chunk(7,c.pos).get(x,y,z),PUMPKIN);
            found=Some((ox+x,y,oz+z));
            break 'outer;
        }
    }}
    assert!(found.is_some(),"nenhum fruto natural na amostra");
    println!("Seed 7, fruto natural em {found:?}.");
}
