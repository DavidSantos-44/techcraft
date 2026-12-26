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
            #[cfg(feature="qa-hay-interactions")]
            let range=if crate::hay_native::signal_support(world,p){48.}else{22.};
            #[cfg(not(feature="qa-hay-interactions"))]
            let range=22.;
            dp.dot(dp) <= range*range && world.get_block(p)==crate::block::CAMPFIRE_LIT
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
            #[cfg(feature="qa-hay-interactions")]
            let puff={
                let mut puff=puff;
                // Mojang's stated open-air columns: ordinary ~10 blocks,
                // hay signal 24. The engine particle carrier is calibrated
                // to those heights, not a clone of client particle physics.
                let height=if crate::hay_native::signal_support(world,pos){24.}else{10.};
                let clearance=crate::raycast::raycast_collision(world,puff.pos,Vec3::new(0.,1.,0.),height)
                    .map_or(height,|hit|hit.distance);
                if clearance<0.7{continue;}
                puff.vel=Vec3::new(0.,1.6+j(20)*0.16,0.);
                puff.life=(clearance-0.10)/puff.vel.y;
                puff.gravity=0.;puff.drag=0.;
                puff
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
        // O atlas da mão já contém todos os sprites de alimento, inclusive
        // quando as camadas opcionais de drops são limitadas pela GPU.
        self.campfire_food_vertices_with(out, |id| {
            crate::viewmodel::sprite_atlas().itens.get(&id)?.camada.try_into().ok()
        });
    }

    fn campfire_food_vertices_with(
        &self, out: &mut Vec<GpuVertex>, sprite: impl Fn(crate::item::ItemId) -> Option<u16>,
    ) {
        if self.campfire_view.sites.is_empty() { return; }
        for pos in self.campfire_view.nearby(self.player.pos) {
            let p = Vec3::new(pos.x as f32+0.5,pos.y as f32+0.45,pos.z as f32+0.5);
            let d = p-self.player.pos;
            if d.dot(d)>32.0*32.0 { continue; }
            let Some(slots) = self.campfires.slots_at(pos) else { continue; };
            let light = self.light_at(p+Vec3::new(0.0,0.10,0.0));
            for (i,slot) in slots.iter().enumerate() {
                let Some(slot) = slot else { continue; };
                // ItemDef::tile pode ser um material reaproveitado, por
                // exemplo baiacu para bacalhau. Use a arte do próprio item.
                let Some(tile) = sprite(slot.input.item)
                    .or_else(|| self.items.get(slot.input.item).map(|def| def.tile))
                else { continue; };
                let x = if i%2==0 {-0.24} else {0.24};
                let z = if i/2==0 {-0.24} else {0.24};
                push_box(out,p+Vec3::new(x,0.0,z),Vec3::new(-0.17,0.0,-0.17),Vec3::new(0.17,0.035,0.17),
                    i as f32*std::f32::consts::FRAC_PI_2,tile,tile,[1.0;3],light);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::CAMPFIRE_LIT,
        cat_qa::visual::tests::{png, Scratch},
        item::{ItemStack, ITEM_COD, ITEM_POTATO, ITEM_RAW_BEEF, ITEM_SALMON},
        texpack,
        texture::{generate_atlas, TILE_SIZE},
    };
    use std::fs;

    #[test]
    fn campfire_preserva_sprite_local_e_camadas_da_mao() {
        let tmp = Scratch::new("campfire-sprites");
        let textures = tmp.0.join("assets/minecraft/textures/item");
        fs::create_dir_all(&textures).unwrap();
        let foods = [
            (ITEM_COD, "cod", 191),
            (ITEM_SALMON, "salmon", 208),
            (ITEM_RAW_BEEF, "beef", 223),
            (ITEM_POTATO, "potato", 255),
        ];
        for (_, name, alpha) in foods {
            fs::write(textures.join(format!("{name}.png")), png(16, 16, alpha)).unwrap();
        }
        let pack = texpack::load_from_path(&tmp.0).unwrap();
        let mut base = generate_atlas();
        texpack::apply_pack_to_atlas(&pack, &mut base);
        let atlas = crate::viewmodel::SpriteAtlas::com_pacote(&base, Some(&pack));

        let pos = IVec3::new(4, 90, 4);
        let mut app = App::build(crate::audio::AudioEngine::silent_for_test);
        app.world = World::new(2);
        app.player.pos = Vec3::new(4.5, 91.0, 6.0);
        app.world.set_block(pos, CAMPFIRE_LIT);
        app.campfire_view.refresh(&app.world, pos);
        for (id, _, _) in foods {
            let selected = app.survival.inventory.selected;
            app.survival.inventory.slots[selected] = Some(ItemStack::new(&app.items, id, 1));
            assert!(app.use_campfire(pos));
            assert!(app.survival.inventory.held().is_none());
        }
        let choose = |id| atlas.itens.get(&id)?.camada.try_into().ok();
        let mut vertices = Vec::new();
        app.campfire_food_vertices_with(&mut vertices, choose);
        assert_eq!(vertices.len(), 4 * 36);
        let bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
        for ((id, _, alpha), mesh) in foods.into_iter().zip(vertices.chunks_exact(36)) {
            let layer = u32::from(choose(id).unwrap());
            assert!(mesh.iter().all(|v| v.tile == layer));
            assert_ne!(layer, u32::from(app.items.get(id).unwrap().tile));
            assert!(layer < atlas.uv_debug_camada);
            let start = (layer - atlas.primeira_camada) as usize * bytes;
            let pixels = &atlas.camadas[start..start + bytes];
            assert_eq!(pixels[3], alpha); // PNG local, não o material fallback.
            assert_eq!(pixels.chunks_exact(4).filter(|px| px[3] == alpha).count(), bytes / 4);
        }
        // O caminho usado no quadro também aponta para o atlas da mão,
        // sem depender de arquivos locais no ambiente dos testes.
        let mut quadro = Vec::new();
        app.campfire_food_vertices(&mut quadro);
        assert_eq!(quadro.len(), vertices.len());
        let hand = crate::viewmodel::sprite_atlas();
        for ((id, _, _), mesh) in foods.into_iter().zip(quadro.chunks_exact(36)) {
            assert!(mesh.iter().all(|v| v.tile == hand.itens[&id].camada));
        }
        // Sem uma fogueira ao alcance, não consulta o atlas.
        app.player.pos.x += 60.0;
        vertices.clear();
        app.campfire_food_vertices_with(&mut vertices, |_| panic!("item fora da vista"));
        assert!(vertices.is_empty());
        println!("CAMPFIRE_LOCAL_SPRITES_OK slots=4 vertices=144 new_layers=0");
    }
}

#[cfg(all(test,feature="qa-hay-interactions"))]
#[test]
fn hay_native_smoke_live_emitter_and_particle_pool(){
    use crate::{block::{STONE,AIR,CAMPFIRE_LIT,CAMPFIRE_UNLIT},hay_native as h};
    let mut world=World::new(7);let pos=IVec3::new(8,160,8);let below=pos+IVec3::new(0,-1,0);
    for y in 160..=187{world.set_block_quiet(IVec3::new(8,y,8),AIR);}
    world.set_block_quiet(pos,CAMPFIRE_LIT);world.set_block_quiet(below,STONE);
    let mut view=CampfireView::default();view.refresh(&world,pos);
    let emit=|v:&mut CampfireView,w:&World,eye:Vec3|{
        let mut ps=crate::anim::ParticleSystem::new(2,1);
        for _ in 0..4{v.emit_smoke(w,eye,0.1,&mut ps);}ps
    };
    let eye=Vec3::new(8.5,161.,9.5);
    let measure=|mut ps:crate::anim::ParticleSystem|{
        assert_eq!(ps.len(),1);let origin=ps.particles()[0].pos.y;let mut height=0_f32;
        for _ in 0..200{ps.update(0.1);for p in ps.particles(){height=height.max(p.pos.y-origin);}}
        assert!(ps.is_empty());height
    };
    let ordinary=measure(emit(&mut view,&world,eye));assert!((9.6..=10.).contains(&ordinary),"{ordinary}");
    for a in 0..3{
        world.set_block_quiet(below,h::block(a));view.smoke_clock=0.;
        let signal=measure(emit(&mut view,&world,eye));assert!((23.6..=24.).contains(&signal),"{signal}");
    }
    // Support is read at emission time, not cached or persisted.
    world.set_block_quiet(below,STONE);view.smoke_clock=0.;
    assert!((9.6..=10.).contains(&measure(emit(&mut view,&world,eye))));
    world.set_block_quiet(below,h::block(1));view.smoke_clock=0.;
    world.set_block_quiet(pos+IVec3::new(0,1,0),STONE);
    assert!(emit(&mut view,&world,eye).is_empty());
    world.set_block_quiet(pos+IVec3::new(0,1,0),AIR);view.smoke_clock=0.;
    world.set_block_quiet(pos,CAMPFIRE_UNLIT);
    assert!(emit(&mut view,&world,eye).is_empty());
    println!("HAY_NATIVE_SIGNAL_OK ordinary={ordinary} signal=24 support_change=1 obstruction=1 unlit=1 actual_particles=1");
}
