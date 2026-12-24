use jogo_voxel::{
    block::{bed_block,AIR,STONE},
    building::{bed_exists_near,bed_spawn,place_bed,probe_bed_respawn,registered_bed_foot,BedRespawnProbe},
    chunk::ChunkPos, math::{IVec3,Vec3}, save::{game_from_bytes,game_to_bytes,PlayerSave},
    survival::SurvivalState,world::World,
};
const FOOT:IVec3=IVec3::new(7,100,8);
const HEAD:IVec3=IVec3::new(8,100,8);
const ADJ:IVec3=IVec3::new(7,100,9);
const ORIGIN:Vec3=Vec3::new(3.5,100.0,10.5);
fn scene()->World{
 let mut w=World::new(17);
 for x in 2..=13 {for z in 2..=13 {w.set_block_quiet(IVec3::new(x,99,z),STONE);}}
 assert!(place_bed(&mut w,FOOT,2));w
}
fn reopen(w:&World, spawn:Vec3)->(World,Vec3){
 let p=PlayerSave::new(ORIGIN,0.0,0.0,spawn,SurvivalState::new());
 let bytes=game_to_bytes(w,Some(&p),&Default::default());
 let copy=game_from_bytes(&bytes).unwrap();
 let loaded=copy.player.unwrap();
 assert_eq!(loaded.pos,ORIGIN,"abrir mundo não executa respawn");
 assert_eq!(game_to_bytes(&copy.world,Some(&loaded),&Default::default()),bytes);
 (copy.world,loaded.spawn)
}
fn cover(w:&mut World){
 for x in 5..=10 {for z in 6..=11 {w.set_block_quiet(IVec3::new(x,101,z),STONE);}}
}
#[test]
fn reabre_com_cama_original_ou_removida_sem_confundir_vizinha(){
 let mut w=scene();
 let spawn=bed_spawn(&w,HEAD).unwrap();
 assert_eq!(registered_bed_foot(spawn),Some(FOOT));
 assert_eq!(registered_bed_foot(ORIGIN),None);
 let (copy,marked)=reopen(&w,spawn);
 assert_eq!(probe_bed_respawn(&copy,marked),BedRespawnProbe::Ready(spawn));
 w.set_block_quiet(FOOT,AIR);
 w.set_block_quiet(HEAD,AIR);
 let (copy,marked)=reopen(&w,spawn);
 assert!(!bed_exists_near(&copy,marked),"sem cama rebaixa a flag antiga em load");
 assert_eq!(marked,spawn,"mas deixa o spawn salvo apontando o chão vazio");
 assert_eq!(probe_bed_respawn(&copy,marked),BedRespawnProbe::Missing);
 assert!(place_bed(&mut w,ADJ,2));
 let (copy,marked)=reopen(&w,spawn);
 assert!(bed_exists_near(&copy,marked),"outra cama passa no teste antigo de identidade");
 assert_eq!(probe_bed_respawn(&copy,marked),BedRespawnProbe::Missing);
 cover(&mut w);
 let (copy,marked)=reopen(&w,spawn);
 assert!(bed_exists_near(&copy,marked));
 assert_eq!(probe_bed_respawn(&copy,marked),BedRespawnProbe::Missing);
}
#[test]
fn original_bloqueada_procura_saida_e_encerra_se_todas_bloqueadas(){
 let mut w=scene();
 let spawn=bed_spawn(&w,HEAD).unwrap();
 assert!(place_bed(&mut w,ADJ,2));
 w.set_block_quiet(IVec3::new(FOOT.x,101,FOOT.z),STONE);
 let (copy,marked)=reopen(&w,spawn);
 let BedRespawnProbe::Ready(landing)=probe_bed_respawn(&copy,marked) else { panic!("rua livre ao lado"); };
 assert_ne!(landing,marked);
 assert_eq!(landing.y,100.0);
 cover(&mut w);
 let (copy,marked)=reopen(&w,spawn);
 assert!(bed_exists_near(&copy,marked),"legado enviava jogador pro teto");
 assert_eq!(probe_bed_respawn(&copy,marked),BedRespawnProbe::Obstructed);
 w.set_block_quiet(HEAD,bed_block(true,3));
 let (copy,marked)=reopen(&w,spawn);
 assert_eq!(probe_bed_respawn(&copy,marked),BedRespawnProbe::Missing);
}
#[test]
fn nao_residente_e_desconhecida_sem_gerar_chunk(){
 let mut w=scene();
 let spawn=bed_spawn(&w,FOOT).unwrap();
 w.remove_chunk(ChunkPos::from_world(FOOT.x,FOOT.z));
 assert_eq!(probe_bed_respawn(&w,spawn),BedRespawnProbe::Unknown);
 assert_eq!(w.chunks().count(),0);
 let foot=IVec3::new(15,100,8);
 w.set_block_quiet(foot,bed_block(false,2));
 let spawn=bed_spawn(&w,foot).unwrap();
 assert_eq!(probe_bed_respawn(&w,spawn),BedRespawnProbe::Unknown);
 assert!(w.chunk(ChunkPos::from_world(16,8)).is_none());
}

#[test]
fn cama_natural_sem_chunk_salvo_volta_no_prime_normal_sem_prime_extra(){
 use jogo_voxel::{streaming::{ChunkStreamer,StreamConfig},village::village_plan};
 let seed=20261212;
 let plan=village_plan(seed,(0,0)).unwrap();
 let mut original=World::new(seed);
 let mut marker=None;
 for house in &plan.houses {
  let cp=ChunkPos::from_world(house.bed.x,house.bed.z);
  original.ensure_chunk(cp);
  let Some(spawn)=bed_spawn(&original,house.bed) else {continue;};
  let center=ChunkPos::from_world(spawn.x.floor() as i32,spawn.z.floor() as i32);
  let mut streamer=ChunkStreamer::new(StreamConfig{radius:6,unload_margin:1,load_budget:4});
  streamer.prime(&mut original,center,2);
  if matches!(probe_bed_respawn(&original,spawn),BedRespawnProbe::Ready(_)) {
   marker=Some((spawn,center)); break;
  }
 }
 let (spawn,center)=marker.expect("cama real da vila com passagem");
 let (mut copy,marked)=reopen(&original,spawn);
 assert_eq!(copy.chunks().count(),0,"chunks originais gerados não serializados");
 assert_eq!(probe_bed_respawn(&copy,marked),BedRespawnProbe::Unknown);
 assert_eq!(copy.chunks().count(),0,"prime não ocorre durante classificação/carregamento");
 let mut streamer=ChunkStreamer::new(StreamConfig{radius:6,unload_margin:1,load_budget:4});
 assert_eq!(streamer.prime(&mut copy,center,2).len(),25);
 assert!(matches!(probe_bed_respawn(&copy,marked),BedRespawnProbe::Ready(_)));
 assert_eq!(copy.chunks().count(),25,"somente prime de 5x5 já usado pela casca");
 assert_eq!(probe_bed_respawn(&copy,ORIGIN),BedRespawnProbe::NotBed);
}
