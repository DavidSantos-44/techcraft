//! Placa de pedra fabricada. A armadilha legada do templo (ID 209)
//! continua independente. A ocupação só existe na simulação ativa.
use std::collections::{HashMap, HashSet};
use crate::{
    block::{is_stone_plate, STONE_PLATE_OFF, STONE_PLATE_ON},
    jardim_palido::{PLATE_OFF as PALE_PLATE_OFF, PLATE_ON as PALE_PLATE_ON},
    math::{Aabb, IVec3, Vec3},
    redstone::Redstone, world::World,
};
pub const SAMPLE_SECS:f32=0.05;
/// Java 1.21.1: desde a transição subida ou a última rechecagem.
pub const RECHECK_TICKS:u64=20;
const DOWN:IVec3=IVec3::new(0,-1,0);

pub fn support_ok(world:&World, plate:IVec3)->bool {
    let floor=plate+DOWN;
    let id=world.get_block(floor);
    world.is_solid(floor) && (crate::block::is_full_cube(id)
        || crate::block::shape_boxes(id).iter().any(|(min,max)|
            max[1]==1. && min[0]<=0.4375 && min[2]<=0.4375
                && max[0]>=0.5625 && max[2]>=0.5625))
}

/// Prova geométrica só na base de um ator já simulado. Visita as
/// células no plano dos pés sob a largura real do ator.
pub fn contacts(world:&World, body:Aabb, mut hit:impl FnMut(IVec3)) {
    let plane=body.min.y;
    if !plane.is_finite() || plane < 0. || plane >= crate::chunk::WORLD_HEIGHT as f32
        || !body.min.x.is_finite() || !body.max.x.is_finite()
        || !body.min.z.is_finite() || !body.max.z.is_finite() { return; }
    let y=plane.floor() as i32;
    let yf=y as f32;
    if plane >= yf+0.25 { return; }
    for x in body.min.x.floor() as i32..=body.max.x.floor() as i32 {
        for z in body.min.z.floor() as i32..=body.max.z.floor() as i32 {
            let p=IVec3::new(x,y,z);
            let id=world.get_block(p);
            if !is_stone_plate(id) && id!=PALE_PLATE_OFF && id!=PALE_PLATE_ON { continue; }
            let sensor=Aabb{
                min:Vec3::new(x as f32+0.0625,yf,z as f32+0.0625),
                max:Vec3::new(x as f32+0.9375,yf+0.25,z as f32+0.9375),
            };
            if body.intersects(sensor) && support_ok(world,p) { hit(p); }
        }
    }
}

#[derive(Default)]
pub struct StonePlates {
    tick:u64,
    check_at:HashMap<IVec3,u64>,
}
impl StonePlates {
    /// Uma lista deduplicada produzida pela física, nunca por uma
    /// varredura dos chunks. Ausência é reavaliada só para as ligadas.
    pub fn step(&mut self, world:&mut World, redstone:&mut Redstone, positions:HashSet<IVec3>,
        active:impl Fn(IVec3)->bool, elapsed_ticks:u64) -> Vec<IVec3>
    {
        if elapsed_ticks==0 { return Vec::new(); }
        self.tick=self.tick.saturating_add(elapsed_ticks);
        let mut entered:Vec<_>=positions.iter().copied().collect();
        entered.sort_unstable_by_key(|p|(p.x,p.y,p.z));
        let mut changes=Vec::new();
        let next=self.tick.saturating_add(RECHECK_TICKS);
        for p in entered {
            let id=world.get_block(p);
            if !active(p) || (id!=STONE_PLATE_OFF && id!=PALE_PLATE_OFF) || !support_ok(world,p) { continue; }
            self.check_at.insert(p,next);
            world.set_block_quiet(p,if id==PALE_PLATE_OFF{PALE_PLATE_ON}else{STONE_PLATE_ON});
            redstone.notify_stone_plate(p);
            changes.push(p);
        }
        // Contatos de uma placa já ligada não prorrogam o prazo. Só
        // a própria rechecagem marcada pode adiar a próxima por 20 ticks.
        let tick=self.tick;
        for (&p,at) in &mut self.check_at {
            if *at<=tick && positions.contains(&p) && active(p) {
                *at=next;
            }
        }
        changes.extend(self.release_where(world,redstone,|p,at| !active(p) || at<=tick));
        changes
    }
    pub fn release_where(&mut self, world:&mut World, redstone:&mut Redstone,
        mut release:impl FnMut(IVec3,u64)->bool) -> Vec<IVec3>
    {
        let mut changes=Vec::new();
        self.check_at.retain(|&p,&mut at|{
            let id=world.get_block(p);
            if id!=STONE_PLATE_ON && id!=PALE_PLATE_ON {
                redstone.notify_stone_plate(p);
                return false;
            }
            if !support_ok(world,p) || release(p,at) { changes.push(p); false } else { true }
        });
        changes.sort_unstable_by_key(|p|(p.x,p.y,p.z));
        for &p in &changes {
            let off=if world.get_block(p)==PALE_PLATE_ON{PALE_PLATE_OFF}else{STONE_PLATE_OFF};
            world.set_block_quiet(p,off);
            redstone.notify_stone_plate(p);
        }
        changes
    }
}
