use jogo_voxel::{bell::{self,HEARD_TICKS,RING_TICKS},block::{AIR,STONE,LEVER_OFF,LEVER_ON,is_full_cube},
    building::place_bed,chunk::ChunkPos,item::{ItemRegistry,ItemStack,ITEM_BELL,ITEM_WOODEN_PICKAXE},
    math::{IVec3,Vec3},mobs::{Mob,MobKind,MobState,update_mobs},village::VillagerData,world::World,
    survival::block_drops_with,save};
const AT:IVec3=IVec3::new(8,160,8);
fn floor(w:&mut World,x0:i32,x1:i32,z0:i32,z1:i32){
    for x in x0..=x1{for z in z0..=z1{w.set_block_quiet(IVec3::new(x,159,z),STONE);}}
}
fn strike(w:&mut World,m:&mut[Mob],p:IVec3,f:u8)->Option<usize>{
    let mut b=std::mem::take(&mut w.bells);let r=b.ring(w,m,p,f);w.bells=b;r
}
fn tick(w:&mut World,m:&mut[Mob])->Vec<IVec3>{
    let mut b=std::mem::take(&mut w.bells);let r=b.tick(w,m);w.bells=b;r
}
fn person(id:u64,p:Vec3,bed:IVec3)->Mob{
    let mut m=Mob::new(MobKind::Villager,p,id);m.id=id;
    m.villager=Some(VillagerData::new(None,bed,bed,bed,bed));m.think_timer=1000.;m
}
#[test]
fn village_bell_hearing_ring_exact_ticks_and_real_hide_route(){
    let mut w=World::new(91101);floor(&mut w,1,45,1,14);
    let bed=IVec3::new(12,160,10);assert!(place_bed(&mut w,bed,0));
    w.set_block_quiet(AT,bell::block(0));
    let center=Vec3::new(8.5,160.5,8.5);
    let mut mobs=[person(91,Vec3::new(4.5,160.,8.5),bed),
        person(92,center+Vec3::new(32.,0.,0.),bed),
        person(93,center+Vec3::new(32.01,0.,0.),bed),
        Mob::new(MobKind::Golem,center,94)];
    assert_eq!(strike(&mut w,&mut mobs,AT,1),Some(2));
    assert_eq!(mobs.map(|m|m.bell_alert_ticks()),[300,300,0,0]);
    let mut rows=vec![mobs[0]];let start=rows[0].pos;let mut arrived=false;
    for i in 0..300{
        assert!(tick(&mut w,&mut mobs).is_empty());
        if i<49{assert_eq!(w.bells.ring_state(AT).unwrap().remaining,RING_TICKS-i as u16-1);}
        if i==49{assert!(w.bells.ring_state(AT).is_none());}
        assert_eq!(mobs[0].bell_alert_ticks(),HEARD_TICKS-i as u16-1);
        if i<125{
            // A IA real percorre a rota de abrigo; não desloca por
            // alerta. Compare por tick e não confunda degrau com teleporte.
            let previous=rows[0].pos;update_mobs(&mut rows,&w,center,false,1.,0.05);
            let delta=rows[0].pos-previous;assert!(delta.x*delta.x+delta.z*delta.z<0.5*0.5);
            if rows[0].state==MobState::Home && (rows[0].pos-start).length()>3.&&rows[0].vel.x.abs()<0.001&&rows[0].vel.z.abs()<0.001{arrived=true;}
        }
    }
    assert!(arrived,"aldeão não chegou ao leito: {:?}",rows[0].pos);
    assert_eq!(mobs[0].bell_alert_ticks(),0);assert!(w.bells.ring_state(AT).is_none());
    println!("VILLAGE_BELL_ALERT_OK heard=2 outside=1 golem=0 ring_ticks=50 memory_ticks=300 real_route=1 no_teleport=1");
}
#[test]
fn village_bell_redstone_edges_and_cold_load_do_not_repeat(){
    let mut w=World::new(91102);floor(&mut w,1,14,1,14);
    w.set_block_quiet(AT,bell::block(2));let lever=AT+IVec3::new(1,0,0);
    w.set_block_quiet(lever,LEVER_OFF);
    assert!(tick(&mut w,&mut[]).is_empty());
    w.set_block_quiet(lever,LEVER_ON);
    assert_eq!(tick(&mut w,&mut[]),vec![AT]);assert_eq!(w.bells.ring_state(AT).unwrap().remaining,50);
    for _ in 0..60{assert!(tick(&mut w,&mut[]).is_empty());}
    assert!(w.bells.ring_state(AT).is_none());
    w.set_block_quiet(lever,LEVER_OFF);assert!(tick(&mut w,&mut[]).is_empty());
    w.set_block_quiet(lever,LEVER_ON);assert_eq!(tick(&mut w,&mut[]),vec![AT]);
    let cp=ChunkPos::new(0,0);let chunk=w.remove_chunk(cp).unwrap();assert!(w.bells.is_empty());
    w.insert_chunk(chunk);assert!(w.bells.ring_state(AT).is_none());assert!(tick(&mut w,&mut[]).is_empty());
    // Save reabre orientado/energizado sem repetir o toque anterior.
    let bytes=save::game_to_bytes(&w,None,&Default::default());let mut loaded=save::game_from_bytes(&bytes).unwrap().world;
    assert_eq!(loaded.get_block(AT),bell::block(2));assert!(loaded.bells.ring_state(AT).is_none());
    assert!(tick(&mut loaded,&mut[]).is_empty());
    loaded.set_block_quiet(lever,LEVER_OFF);tick(&mut loaded,&mut[]);
    loaded.set_block_quiet(lever,LEVER_ON);assert_eq!(tick(&mut loaded,&mut[]),vec![AT]);
    loaded.set_block_quiet(AT,AIR);assert!(loaded.bells.is_empty());
    assert_eq!(strike(&mut loaded,&mut[],AT,0),None);
    // Sinal continua ligado no chunk vizinho: descarregar e reativar
    // não produz falsa borda de descida/subida.
    let mut seam=World::new(91103);floor(&mut seam,1,30,1,14);
    let p=IVec3::new(15,160,8);let source=p+IVec3::new(1,0,0);
    seam.set_block_quiet(p,bell::block(0));seam.set_block_quiet(source,LEVER_OFF);
    assert!(tick(&mut seam,&mut[]).is_empty());
    seam.set_block_quiet(source,LEVER_ON);assert_eq!(tick(&mut seam,&mut[]),vec![p]);
    let chunk=seam.remove_chunk(ChunkPos::new(1,0)).unwrap();
    for _ in 0..60{assert!(tick(&mut seam,&mut[]).is_empty());}
    seam.insert_chunk(chunk);assert!(tick(&mut seam,&mut[]).is_empty());
    println!("VILLAGE_BELL_EDGE_OK rising=4 held_repeat=0 cold_repeat=0 border_repeat=0 reopen_repeat=0 removed=1");
}
#[test]
fn village_bell_registry_floor_and_pickaxe_only(){
    let mut w=World::new(91103);floor(&mut w,1,14,1,14);
    let r=ItemRegistry::new();let pick=Some(ItemStack::new(&r,ITEM_WOODEN_PICKAXE,1));
    for f in 0..4{
        let id=bell::block(f);let d=w.registry.get(id);
        assert_eq!(bell::facing(id),Some(f));assert!(!is_full_cube(id));assert!(d.solid&&!d.opaque);
        assert_eq!(r.item_for_block(id),Some(ITEM_BELL));assert!(block_drops_with(None,id,d,AT,None,&r,None,false).is_empty());
        let drops=block_drops_with(None,id,d,AT,pick,&r,None,false);
        assert_eq!(drops.len(),1);assert_eq!(drops[0].item,ITEM_BELL);assert_eq!(drops[0].count,1);
        w.set_block_quiet(AT,id);assert!(bell::supported(&w,AT));assert_eq!(w.bells.positions().count(),1);
    }
    let mappings=jogo_voxel::vanilla_model::block_mappings();
    for f in 0..4{assert!(mappings.iter().any(|m|m.block==bell::block(f)&&m.blockstate=="bell"&&m.state.contains(&("attachment","floor"))));}
    let support=AT+IVec3::new(0,-1,0);w.set_block_quiet(support,AIR);assert_eq!(strike(&mut w,&mut[],AT,0),None);
    assert_eq!(ITEM_BELL.0,782);assert_eq!(bell::FIRST.0,817);assert_eq!(bell::LAST.0,820);
    println!("VILLAGE_BELL_FLOOR_OK orientations=4 ids=817-820 item=782 pickaxe_drop=1 hand_drop=0 no_support=0");
}

#[test]
fn village_bell_local_model_and_animation_preserve_uv(){
    use std::collections::HashMap;
    use jogo_voxel::{vanilla_data::parse_json,vanilla_model::bake_models,mob_model::{self,EntitySheet}};
    let mut states=HashMap::new();let mut models=HashMap::new();
    // Fixture own asymmetric support / original mapping path, no
    // Minecraft asset in CI. Runtime uses the player's actual JSON.
    states.insert("bell".into(),parse_json(br#"{"variants":{
      "attachment=floor,facing=north,powered=false":{"model":"minecraft:block/bell_floor"},
      "attachment=floor,facing=south,powered=false":{"model":"minecraft:block/bell_floor","y":180},
      "attachment=floor,facing=east,powered=false":{"model":"minecraft:block/bell_floor","y":90},
      "attachment=floor,facing=west,powered=false":{"model":"minecraft:block/bell_floor","y":270}
    }}"#).unwrap());
    models.insert("block/bell_floor".into(),parse_json(br##"{"textures":{"s":"minecraft:block/bell_top"},"elements":[{"from":[0,0,6],"to":[3,16,10],"faces":{"north":{"texture":"#s"},"south":{"texture":"#s"},"east":{"texture":"#s"},"west":{"texture":"#s"},"up":{"texture":"#s"},"down":{"texture":"#s"}}}]}"##).unwrap());
    let bake=bake_models(&states,&models,jogo_voxel::block::BlockRegistry::new().len());
    for f in 0..4{
        let quads=bake.quads(bell::block(f)).unwrap();assert_eq!(quads.len(),6);
        assert!(quads.iter().all(|q|q.tile==jogo_voxel::texture::TILE_BELL_TOP));
    }
    assert_ne!(bake.quads(bell::block(0)).unwrap()[0].corners,bake.quads(bell::block(2)).unwrap()[0].corners);
    let idle=mob_model::bell_body_parts(0.,0.);
    let (p,r)=bell::swing(bell::Ring{remaining:44,hit_face:0},0,0.);
    let moved=mob_model::bell_body_parts(p,r);
    assert_eq!(idle.len(),2);assert_eq!(moved.len(),2);
    for(a,b)in idle.iter().zip(&moved){for (x,y)in mob_model::part_faces(a).iter().zip(mob_model::part_faces(b)){
        assert_eq!(x.uvs,y.uvs);assert_eq!(x.tile,EntitySheet::BellBody.layer());assert_eq!(x.tile,y.tile);
        assert!(x.uvs.iter().flatten().all(|v|(0.0..=1.0).contains(v)));
    }}
    assert_ne!(mob_model::part_faces(&idle[0])[0].corners,mob_model::part_faces(&moved[0])[0].corners);
    assert_eq!(bell::swing(bell::Ring{remaining:0,hit_face:0},0,0.),(0.,0.));
    assert!(mob_model::procedural_sheet(EntitySheet::BellBody).iter().all(|&v|v==0));
    println!("VILLAGE_BELL_MODEL_OK support_orientations=4 local_json=1 body_parts=2 uv_exact=1 synthesized_art=0");
}
