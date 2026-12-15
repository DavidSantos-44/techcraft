//! Fumaça e comida visível: índice exclusivamente de chunks residentes.
use super::*;
use crate::{anim::Particle, campfire::is_campfire, chunk::{CHUNK_SIZE, SECTION_HEIGHT, SECTIONS_PER_CHUNK}};

#[derive(Default)]
pub(super) struct CampfireView {
    sites: HashMap<ChunkPos, Vec<IVec3>>,
    smoke_clock: f32,
    phase: u32,
}

impl CampfireView {
    pub(super) fn clear(&mut self) {
        self.sites.clear();
        self.smoke_clock = 0.0;
        self.phase = 0;
    }

    pub(super) fn unload(&mut self, pos: ChunkPos) { self.sites.remove(&pos); }

    pub(super) fn refresh(&mut self, world: &World, pos: IVec3) {
        let chunk = ChunkPos::from_world(pos.x,pos.z);
        if is_campfire(world.get_block(pos)) {
            let local = self.sites.entry(chunk).or_default();
            if !local.contains(&pos) { local.push(pos); }
        } else if let Some(local) = self.sites.get_mut(&chunk) {
            local.retain(|&p| p != pos);
            if local.is_empty() { self.sites.remove(&chunk); }
        }
    }

    pub(super) fn load(&mut self, world: &World, cp: ChunkPos) {
        let Some(chunk) = world.chunk(cp) else { self.unload(cp); return; };
        let ids = [crate::block::CAMPFIRE_LIT,crate::block::CAMPFIRE_UNLIT];
        let mut sites = Vec::new();
        for section in 0..SECTIONS_PER_CHUNK {
            let summary = chunk.section_summary(section);
            if !ids.iter().any(|id| summary.id_mask[id.0 as usize / 64] & (1u64 << (id.0 % 64)) != 0) {
                continue;
            }
            let y0 = section as i32 * SECTION_HEIGHT;
            for y in y0..y0 + SECTION_HEIGHT {
                for z in 0..CHUNK_SIZE { for x in 0..CHUNK_SIZE {
                    if is_campfire(chunk.get(x,y,z)) {
                        sites.push(IVec3::new(cp.x*CHUNK_SIZE+x,y,cp.z*CHUNK_SIZE+z));
                    }
                }}
            }
        }
        if sites.is_empty() { self.unload(cp); } else { self.sites.insert(cp,sites); }
    }

    fn nearby(&self, pp: Vec3) -> impl Iterator<Item=IVec3> + '_ {
        let p = pp.block_pos();
        let center = ChunkPos::from_world(p.x,p.z);
        (-2..=2).flat_map(move |dz| (-2..=2).filter_map(move |dx| self.sites.get(&center.offset(dx,dz))))
            .flat_map(|list| list.iter().copied())
    }

    pub(super) fn emit_smoke(&mut self, world: &World, eye: Vec3, dt: f32, particles: &mut crate::anim::ParticleSystem) {
        if self.sites.is_empty() { return; }
        self.smoke_clock += dt.min(0.10);
        if self.smoke_clock < 0.30 { return; }
        self.smoke_clock -= 0.30;
        self.phase = self.phase.wrapping_add(1);
        for pos in self.nearby(eye).filter(|&p| {
            let dp = Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5) - eye;
            dp.dot(dp) <= 22.0*22.0 && world.get_block(p)==crate::block::CAMPFIRE_LIT
        }).take(3) {
            let n = self.phase.wrapping_mul(0x9e3779b9)
                ^ (pos.x as u32).wrapping_mul(0x85ebca6b)
                ^ (pos.z as u32).wrapping_mul(0xc2b2ae35);
            let j = |shift: u32| f32::from(((n >> shift)&0xffu32) as u8)/255.0-0.5;
            let puff = Particle {
                pos: Vec3::new(pos.x as f32+0.5+j(0)*0.28,pos.y as f32+0.56,pos.z as f32+0.5+j(8)*0.28),
                vel: Vec3::new(j(16)*0.11,1.10+j(20)*0.16,j(24)*0.11),
                tile: crate::texture::TILE_WOOL,
                tint: [0.64,0.63,0.61],
                age: 0.0, life: 3.15,
                size: 0.11+j(4)*0.035,
                gravity: -0.04, drag: 0.22,
            };
            particles.spawn_particle(puff);
        }
    }
}

impl App {
    pub(super) fn use_campfire(&mut self,pos:IVec3) -> bool {
        use crate::campfire::{recipe_for, set_lit};
        let Some(held) = self.held_stack() else { return false; };
        let shovel = self.items.get(held.item).and_then(|d| d.tool)
            .is_some_and(|tool| tool.kind == crate::block::ToolKind::Shovel);
        let flint = held.item == crate::item::ITEM_FLINT_AND_STEEL;
        if shovel || flint {
            if set_lit(&mut self.world,pos,flint) {
                self.queue_affected(pos);
                self.campfire_view.refresh(&self.world,pos);
                if !self.survival.mode.is_creative() {
                    damage_held_tool(&mut self.survival,&self.items);
                }
            }
            return true;
        }
        if recipe_for(held.item,&self.items).is_none() { return false; }
        let _ = self.campfires.insert(&self.world,pos,&mut self.survival.inventory,self.survival.mode,&self.items);
        true
    }

    pub(super) fn drop_campfire_contents(&mut self,pos:IVec3) {
        let food = self.campfires.take_contents(pos);
        self.campfire_view.refresh(&self.world,pos);
        if !self.survival.mode.is_creative() {
            for stack in food { self.drops.push(DroppedItem::from_block(stack,pos)); }
        }
    }

    pub(super) fn update_campfires(&mut self,dt:f32) {
        let ready = self.campfires.tick(&self.world,dt,&self.items);
        for cooked in ready {
            let lx = if cooked.slot%2 == 0 {0.24} else {0.76};
            let lz = if cooked.slot/2 == 0 {0.24} else {0.76};
            let p = Vec3::new(cooked.pos.x as f32+lx,cooked.pos.y as f32+0.54,cooked.pos.z as f32+lz);
            self.drops.push(DroppedItem::new(cooked.stack,p,Vec3::new(lx-0.5,0.32,lz-0.5)));
        }
        self.campfire_view.emit_smoke(&self.world,self.player.eye(),dt,&mut self.particles);
    }

    pub(super) fn campfire_food_vertices(&self,out:&mut Vec<GpuVertex>) {
        if self.campfire_view.sites.is_empty() { return; }
        for pos in self.campfire_view.nearby(self.player.pos) {
            let p = Vec3::new(pos.x as f32+0.5,pos.y as f32+0.45,pos.z as f32+0.5);
            let d = p-self.player.pos;
            if d.dot(d)>32.0*32.0 { continue; }
            let Some(slots) = self.campfires.slots_at(pos) else { continue; };
            let light = self.light_at(p+Vec3::new(0.0,0.10,0.0));
            for (i,slot) in slots.iter().enumerate() {
                let Some(slot) = slot else { continue; };
                let Some(def) = self.items.get(slot.input.item) else { continue; };
                let x = if i%2==0 {-0.24} else {0.24};
                let z = if i/2==0 {-0.24} else {0.24};
                push_box(out,p+Vec3::new(x,0.0,z),Vec3::new(-0.17,0.0,-0.17),Vec3::new(0.17,0.035,0.17),
                    i as f32*std::f32::consts::FRAC_PI_2,def.tile,def.tile,[1.0;3],light);
            }
        }
    }
}
