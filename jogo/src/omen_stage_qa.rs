//! Disposable Omen fixture builder, never called by gameplay or worldgen.
//! Uses the proved seed, existing ordinary village materialization and actual
//! chamber plan. All geometry is a private test route, not vanilla structure.
use crate::{block::{self,BlockId,AIR,STONE,GLASS,GLOWSTONE,GOLD_BLOCK,LADDER_SOUTH},
    camara_desafio as cd,chunk::ChunkPos,dye_palette::DyeColor,
    item::{ItemRegistry,ItemStack,ITEM_MILK_BUCKET,ITEM_IRON_SWORD,ITEM_SHIELD,ITEM_BREAD},
    math::{IVec3,Vec3},mobs::MobKind,save::{self,PlayerSave,SaveExtras,VillageSave},
    survival::SurvivalState,village::{self,VillageState},world::World};
use std::collections::{HashMap,HashSet,VecDeque};
pub const SEED:u64=crate::omen_qa::APP_SEED;
pub const SLUG:&str="qa-agouro-compartilhado";
pub const ROOT_MARKER:&str="qa-omen-app-root.txt";
pub const WORLD_MARKER:&str="qa-omen-app-world.txt";
pub const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA OMEN APP ROOT 1\n";
pub const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA OMEN APP WORLD 1\n";
#[cfg(feature="qa-omen-visual14")]
pub const VISUAL_SLUG:&str="qa-agouro-visual-14";
#[cfg(feature="qa-omen-visual14")]
pub const VISUAL_ROOT_MARKER:&str="qa-omen-visual14-root.txt";
#[cfg(feature="qa-omen-visual14")]
pub const VISUAL_WORLD_MARKER:&str="qa-omen-visual14-world.txt";
#[cfg(feature="qa-omen-visual14")]
pub const VISUAL_ROOT_MAGIC:&[u8]=b"TECHCRAFT QA OMEN VISUAL14 ROOT 1\n";
#[cfg(feature="qa-omen-visual14")]
pub const VISUAL_WORLD_MAGIC:&[u8]=b"TECHCRAFT QA OMEN VISUAL14 WORLD 1\n";

pub const BOTTLES:u8=3;
pub const MILK:u8=3;
#[derive(Clone,Debug)]
pub struct Layout{
    pub village:IVec3,pub neutral:IVec3,pub raid:IVec3,pub matrix:IVec3,pub shaft:IVec3,
    pub landing:IVec3,pub trial:IVec3,pub chamber:ChunkPos,pub chamber_y:i32,
    pub red:Vec<IVec3>,pub blue:Vec<IVec3>,pub booth:IVec3,
}
pub fn feet(p:IVec3)->Vec3{Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5)}
fn line(a:IVec3,b:IVec3)->Vec<IVec3>{
    let mut p=a;let mut out=vec![p];while p!=b{if p.x!=b.x{p.x+=(b.x-p.x).signum();}else{p.z+=(b.z-p.z).signum();}out.push(p);}out
}
fn blue_path(start:IVec3,end:IVec3,red:&[IVec3])->Option<Vec<IVec3>>{
    if start.y!=end.y||red.contains(&end){return None;}
    let mut forbid:HashSet<_>=red.iter().copied().skip(1).collect();forbid.insert(end+IVec3::new(0,0,-1));if forbid.contains(&start){return None;}let mut queue=VecDeque::from([start]);let mut prev=HashMap::from([(start,start)]);
    let x0=start.x.min(end.x)-8;let x1=start.x.max(end.x)+8;let z0=start.z.min(end.z)-8;let z1=start.z.max(end.z)+8;
    while let Some(p)=queue.pop_front(){
        if p==end{let mut path=vec![p];let mut q=p;while q!=start{q=prev[&q];path.push(q);}path.reverse();return Some(path);}
        for d in [IVec3::new(1,0,0),IVec3::new(-1,0,0),IVec3::new(0,0,1),IVec3::new(0,0,-1)]{
            let n=p+d;if n.x<x0||n.x>x1||n.z<z0||n.z>z1||forbid.contains(&n)||prev.contains_key(&n){continue;}prev.insert(n,p);queue.push_back(n);
        }
    }None
}
pub fn layout()->Result<Layout,&'static str>{
    let c=village::village_center(SEED,(0,0)).ok_or("vila comprovada ausente")?;let y=c.y+1;
    let mut best:Option<(usize,Layout)>=None;
    for rz in (c.z.div_euclid(256)-1)..=(c.z.div_euclid(256)+1){for rx in (c.x.div_euclid(256)-1)..=(c.x.div_euclid(256)+1){
        let(cp,cy,mirror)=cd::plano(SEED,rx,rz);let mx=if mirror{7}else{8};
        let matrix=IVec3::new(cp.x*16+mx,cy+1,cp.z*16+5);let shaft=IVec3::new(matrix.x,matrix.y,matrix.z-3);
        let landing=shaft+IVec3::new(2,9,0);let top=IVec3::new(shaft.x,y,shaft.z);
        if y-landing.y<8||(feet(landing)-feet(c)).length()<=35.{continue;}
        for dir in [IVec3::new(1,0,0),IVec3::new(-1,0,0),IVec3::new(0,0,1),IVec3::new(0,0,-1)]{
            let neutral=IVec3::new(c.x+dir.x*40,y,c.z+dir.z*40);let raid=IVec3::new(c.x+dir.x*2,y,c.z+dir.z*2);
            if (neutral.x-top.x).abs()+(neutral.z-top.z).abs()>196{continue;}
            let red=line(neutral,raid);let Some(blue)=blue_path(neutral,top,&red)else{continue;};
            if blue.len()>200||blue.len()<6{continue;}
            let booth=raid+IVec3::new(-dir.z*5,0,dir.x*5);
            if blue.iter().any(|p|(p.x-booth.x).abs()<=2&&(p.z-booth.z).abs()<=2){continue;}
            let trial=matrix+IVec3::new(0,0,-2);let score=blue.len()+(y-shaft.y)as usize;
            let l=Layout{village:c,neutral,raid,matrix,shaft,landing,trial,chamber:cp,chamber_y:cy,red,blue,booth};
            if best.as_ref().is_none_or(|(old,_)|score<*old){best=Some((score,l));}
        }
    }}
    best.map(|(_,l)|l).ok_or("nenhuma rota QA próxima e segura")
}
fn set(w:&mut World,p:IVec3,b:BlockId){w.set_block_quiet(p,b);}
fn build_walkway(w:&mut World,l:&Layout){
    let mut walk=HashMap::new();
    for dx in -2..=2{for dz in -2..=2{walk.insert(l.neutral+IVec3::new(dx,0,dz),DyeColor::Yellow.block());}}
    for p in &l.red{walk.insert(*p,DyeColor::Red.block());}for p in &l.blue{walk.insert(*p,DyeColor::Blue.block());}
    walk.insert(l.neutral,GOLD_BLOCK);
    for (&p,&floor) in &walk{
        set(w,p+IVec3::new(0,-1,0),floor);for h in 0..3{set(w,p+IVec3::new(0,h,0),AIR);}
        set(w,p+IVec3::new(0,3,0),if (p.x+p.z).rem_euclid(7)==0{GLOWSTONE}else{STONE});
        for d in [IVec3::new(1,0,0),IVec3::new(-1,0,0),IVec3::new(0,0,1),IVec3::new(0,0,-1)]{
            if !walk.contains_key(&(p+d)){for h in 0..3{set(w,p+d+IVec3::new(0,h,0),if h==1{GLASS}else{STONE});}}
        }
    }
    // Booth: one already-materialized villager, not a fabricated identity.
    for dx in -1..=1{for dz in -1..=1{let p=l.booth+IVec3::new(dx,0,dz);set(w,p+IVec3::new(0,-1,0),STONE);set(w,p+IVec3::new(0,3,0),GLOWSTONE);
        for h in 0..3{set(w,p+IVec3::new(0,h,0),if dx==0&&dz==0{AIR}else{GLASS});}
    }}
    let top=l.blue.last().copied().unwrap();
    for y in l.shaft.y..=top.y+1{
        let p=IVec3::new(l.shaft.x,y,l.shaft.z);set(w,p+IVec3::new(0,0,-1),STONE);set(w,p,LADDER_SOUTH);
        if y<top.y&&y>l.shaft.y+2{
            for d in [IVec3::new(-1,0,0),IVec3::new(1,0,0),IVec3::new(0,0,1)]{set(w,p+d,STONE);}
        }
    }
    // Lower yellow alcove is ABOVE chamber detection range. Drink here,
    // then descend the last nine blocks; no chamber enemies in the alcove.
    for dx in 1..=3{for dz in -1..=1{let p=l.shaft+IVec3::new(dx,9,dz);set(w,p+IVec3::new(0,-1,0),DyeColor::Yellow.block());set(w,p+IVec3::new(0,3,0),GLOWSTONE);
        for h in 0..3{set(w,p+IVec3::new(0,h,0),if (dx==3||dz.abs()==1)&&!(dx==2&&dz==0){GLASS}else{AIR});}
    }}
    for y in l.landing.y..=l.landing.y+2{set(w,IVec3::new(l.shaft.x+1,y,l.shaft.z),AIR);}
    // Leave a real opening from ladder bottom toward the existing matrix.
    for dz in 1..=2{let p=l.shaft+IVec3::new(0,0,dz);set(w,p+IVec3::new(0,-1,0),DyeColor::Blue.block());for h in 0..3{set(w,p+IVec3::new(0,h,0),AIR);}}
    set(w,crate::omen_qa::APP_MARK,GOLD_BLOCK);
}
pub fn verify_route(w:&World,l:&Layout)->bool{
    let top=*l.blue.last().unwrap();let floor_ok=l.red.iter().chain(l.blue.iter()).all(|&p|p==top||w.is_solid(p+IVec3::new(0,-1,0))&&!w.is_solid(p)&&!w.is_solid(p+IVec3::new(0,1,0)));
    floor_ok&&w.get_block(l.matrix)==cd::MATRIZ&&w.is_solid(l.landing+IVec3::new(0,-1,0))&&!w.is_solid(l.landing)&&!w.is_solid(l.landing+IVec3::new(0,1,0))
        &&(l.shaft.y..=top.y+1).all(|y|{let p=IVec3::new(l.shaft.x,y,l.shaft.z);w.get_block(p)==LADDER_SOUTH&&w.is_solid(p+IVec3::new(0,0,-1))})
        &&cd::local(w,feet(l.landing)).is_none()&&cd::local(w,feet(l.trial)).is_some()&&crate::omen_qa::signed_world(w)
}
pub struct Fixture{pub bytes:Vec<u8>,pub layout:Layout,pub villagers:usize}
pub fn build()->Result<Fixture,&'static str>{build_inner(false,false)}
#[cfg(all(test,feature="qa-omen-visual14"))]
pub(crate) fn build_visual14()->Result<Fixture,&'static str>{build_inner(true,false)}
/// Same native geometry with explicit tools/keys/materials for a disposable
/// manual test. The old adjacent and earlier exact diagnostic fixtures remain unchanged.
#[cfg(feature="qa-omen-visual14")]
pub fn build_visual14_playable()->Result<Fixture,&'static str>{build_inner(true,true)}
fn build_inner(_visual14:bool,_kit:bool)->Result<Fixture,&'static str>{
    let l=layout()?;let mut w=World::new(SEED);let cp=ChunkPos::from_world(l.village.x,l.village.z);
    for z in -3..=3{for x in -3..=3{let ch=w.ensure_chunk(cp.offset(x,z));ch.edited=true;}}
    // Preserve existing terrain around the actual chamber; generate the
    // proven native room layout once in its own chunk.
    w.ensure_chunk(l.chamber);if w.get_block(l.matrix)!=cd::MATRIZ{let ch=w.ensure_chunk(l.chamber);cd::gerar(SEED,ch);ch.edited=true;}
    let r=ItemRegistry::new();let mut village=VillageState::default();let mut mobs=Vec::new();let mut chests=HashMap::new();
    let report=village::activate_villages(SEED,&w,&mut village,&mut mobs,&mut chests,feet(l.raid),&r);
    if report.villagers_spawned==0{return Err("vila sem aldeões materializados");}
    let m=mobs.iter_mut().find(|m|m.kind==MobKind::Villager&&m.home_center==Some(l.village)).ok_or("aldeão real ausente")?;m.pos=feet(l.booth);m.vel=Vec3::ZERO;
    build_walkway(&mut w,&l);
    #[cfg(feature="qa-omen-visual14")]
    if _visual14{
        // Private test lane only: same real matrix and protected yellow
        // landing, fixed signed marker and a clear corridor beyond 2.5.
        set(&mut w,crate::omen_qa::VISUAL14_MARK,block::DIAMOND_BLOCK);
        for dz in 1..=14{
            let p=l.matrix+IVec3::new(0,0,dz);
            set(&mut w,p+IVec3::new(0,-1,0),STONE);
            for h in 0..3{set(&mut w,p+IVec3::new(0,h,0),AIR);}
        }
    }
    chests.retain(|p,_|block::is_chest(w.get_block(*p)));
    if !verify_route(&w,&l){return Err("rota QA inválida");}
    let mut s=SurvivalState::new();s.inventory.slots[0]=Some(ItemStack::new(&r,cd::PRESSAGIO,BOTTLES));
    for i in 1..=MILK as usize{s.inventory.slots[i]=Some(ItemStack::new(&r,ITEM_MILK_BUCKET,1));}
    s.inventory.slots[4]=Some(ItemStack::new(&r,ITEM_IRON_SWORD,1));s.inventory.slots[5]=Some(ItemStack::new(&r,ITEM_SHIELD,1));s.inventory.slots[6]=Some(ItemStack::new(&r,ITEM_BREAD,16));
    #[cfg(feature="qa-omen-visual14")]
    if _kit{
        use crate::item::{ITEM_STONE,ITEM_GLASS,ITEM_IRON_PICKAXE};
        for (slot,id,count) in [(7,ITEM_STONE,16),(8,ITEM_GLASS,16),(9,ITEM_IRON_PICKAXE,1),(10,cd::CHAVE,2),(11,cd::SOMBRIA,2)]{
            s.inventory.slots[slot]=Some(ItemStack::new(&r,id,count));
        }
    }
    let dx=l.raid.x-l.neutral.x;let dz=l.raid.z-l.neutral.z;let yaw=(-(dx as f32)).atan2(-(dz as f32));
    // The private VISUAL14 room starts on its protected yellow landing.
    // The original adjacent stage still starts at its unchanged neutral pad.
    let pos=feet(if _visual14{l.landing}else{l.neutral});
    let player=PlayerSave::new(pos,yaw,0.,pos,s);
    let extras=SaveExtras{furnaces:&HashMap::new(),chests:&chests,button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:Some(VillageSave{state:&village,mobs:&mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_extras(&w,Some(&player),&extras);let got=save::game_from_bytes(&bytes).map_err(|_|"fixture DVXL inválida")?;
    let villagers=got.village_mobs.iter().filter(|m|m.kind==MobKind::Villager&&m.health>0.).count();
    if villagers==0||!verify_route(&got.world,&l)||got.player.as_ref().is_none_or(|p|p.pos!=pos||p.survival.inventory.count_item(cd::PRESSAGIO)!=u32::from(BOTTLES)){return Err("reabertura da fixture não conserva rota/inventário/vila");}
    #[cfg(feature="qa-omen-visual14")]
    if _kit{
        let inv=&got.player.as_ref().ok_or("fixture sem jogador")?.survival.inventory;
        for (id,n) in [(crate::item::ITEM_STONE,16),(crate::item::ITEM_GLASS,16),(crate::item::ITEM_IRON_PICKAXE,1),(cd::CHAVE,2),(cd::SOMBRIA,2)]{
            if inv.count_item(id)!=n{return Err("kit QA não preservado");}
        }
    }
    Ok(Fixture{bytes,layout:l,villagers})
}
