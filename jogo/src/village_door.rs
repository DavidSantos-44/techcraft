//! Reutiliza a abertura normal e fecha somente portas que este aldeão
//! pediu para abrir. Yarn 1.21.1 OpenDoorsTask: alcance 2, raio de
//! outros caminhos 3. Memória do percurso é transitória neste perfil.
//! O fechamento é deliberadamente conservador com outros corpos.
use crate::{block::{door_info,door_powered,facing_offset},math::{Aabb,IVec3,Vec3},mobs::{Mob,MobKind},world::World};
pub const REACH:f32=2.;
pub const OTHER_PATH_RADIUS:f32=3.;
const MAX_CLOSES_PER_TICK:usize=4;

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct DoorVisit{pub lower:IVec3,pub facing:u8,from_side:f32}
fn center(p:IVec3)->Vec3{Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5)}
fn along(p:Vec3,door:IVec3,facing:u8)->f32{
    let(dx,dz)=facing_offset(facing);let d=p-center(door);
    d.x*dx as f32+d.z*dz as f32
}
pub fn pair(world:&World,p:IVec3,open:bool,facing:u8)->bool{
    let upper=p+IVec3::new(0,1,0);
    world.is_resident(p)&&world.is_resident(upper)&&
        door_info(world.get_block(p))==Some((false,open,facing))&&
        door_info(world.get_block(upper))==Some((true,open,facing))&&
        !door_powered(world.get_block(p))&&!door_powered(world.get_block(upper))
}
pub fn record(world:&World,p:IVec3,pos:Vec3)->Option<DoorVisit>{
    let Some((false,false,facing))=door_info(world.get_block(p))else{return None;};
    if !pair(world,p,false,facing){return None;}
    let a=along(pos,p,facing);
    // Só há uma travessia comprovável se abriu de um dos lados.
    if a.abs()<0.10{return None;}
    Some(DoorVisit{lower:p,facing,from_side:a.signum()})
}
fn cell(p:IVec3)->Aabb{
    let min=Vec3::new(p.x as f32,p.y as f32,p.z as f32);
    Aabb{min,max:min+Vec3::new(1.,2.,1.)}
}
fn body_clear(p:IVec3,player:Vec3,mobs:&[Mob],owner:u64)->bool{
    let bb=cell(p);
    let player_box=crate::physics::Player::new(player).aabb();
    if bb.intersects(player_box){return false;}
    !mobs.iter().any(|m|{
        if m.id==owner||m.health<=0.{return false;}
        if bb.intersects(m.aabb()){return true;}
        m.kind==MobKind::Villager&&(m.pos-center(p)).length()<OTHER_PATH_RADIUS&&
            m.villager.and_then(|d|d.poi_route).is_some_and(|r|r.waypoint().block_pos()==p)
    })
}
pub fn collect(world:&World,mobs:&mut[Mob],player:Vec3,opening:&[IVec3],closed:&mut Vec<(IVec3,u8)>){
    for i in 0..mobs.len(){
        let Some(v)=mobs[i].villager.and_then(|d|d.door_visit)else{continue;};
        let p=v.lower;let pos=mobs[i].pos;
        if mobs[i].health<=0.||!world.is_resident(pos.block_pos()){continue;}
        if !world.is_resident(p)||!world.is_resident(p+IVec3::new(0,1,0)){continue;}
        if opening.contains(&p)&&pair(world,p,false,v.facing){continue;}
        if !pair(world,p,true,v.facing)||(pos-center(p)).length()>REACH{
            mobs[i].villager.as_mut().unwrap().door_visit=None;continue;
        }
        let safe_cross=along(pos,p,v.facing)*v.from_side< -0.5-mobs[i].def().half_width;
        let returning=mobs[i].villager.and_then(|d|d.poi_route).is_some_and(|r|r.waypoint().block_pos()==p);
        if returning||!safe_cross||cell(p).intersects(mobs[i].aabb())||closed.len()>=MAX_CLOSES_PER_TICK{continue;}
        if !body_clear(p,player,mobs,mobs[i].id){continue;}
        if !closed.iter().any(|(q,_)|*q==p){closed.push((p,v.facing));}
        mobs[i].villager.as_mut().unwrap().door_visit=None;
    }
}
/// Casca valida de novo as duas metades, estado e orientação. Não
/// alterna uma porta que já foi fechada ou passou a receber redstone.
pub fn apply(world:&mut World,p:IVec3,facing:u8)->bool{
    pair(world,p,true,facing)&&crate::building::toggle_door(world,p)==Some(false)
}
