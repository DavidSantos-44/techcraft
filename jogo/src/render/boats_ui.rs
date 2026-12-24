//! Casca do barco de carvalho: entrada, pose da câmera e malha simples.
use super::*;
use crate::{audio::Material, item::ITEM_OAK_BOAT};

impl App {
    pub(super) fn use_boat(&mut self, eye: Vec3, dir: Vec3) -> bool {
        if self.boats.ridden().is_some() || self.carts.ridden().is_some() || self.horses.ridden().is_some() { return false; }
        let sneaking = sneak_pressed(self.mod_keys());
        if !self.boats.boats().is_empty() && !sneaking {
            if let Some(id) = self.boats.target(&self.world, eye, dir, 4.0) {
                if self.boats.board(&self.world, id, self.player.pos) {
                    self.apply_boat_seat();
                }
                return true;
            }
        }
        if !self.held_stack().is_some_and(|stack| stack.item == ITEM_OAK_BOAT && stack.count == 1) {
            return false;
        }
        let Some(aim) = crate::boat::water_target(&self.world, eye, dir, 5.0) else { return false };
        #[cfg(all(test,feature="qa-vehicle-names"))]
        let named_place=self.vehicle_name_session.as_mut().map(|session|session.ledger.place_boat(&self.world,&mut self.boats,&mut self.survival.inventory,self.survival.mode.is_creative(),aim,self.player.yaw,&self.items));
        #[cfg(not(all(test,feature="qa-vehicle-names")))]
        let named_place:Option<Option<crate::boat::BoatId>>=None;
        if let Some(placed)=named_place{
            if placed.is_none(){return false;}
        }else{
            if self.boats.place(&self.world, aim, self.player.yaw).is_none() { return false; }
            if self.survival.mode == GameMode::Survival {
                let slot = self.survival.inventory.selected;
                self.survival.inventory.consume_from(slot, 1);
            }
        }
        let (listener, right) = (self.player.eye(), self.right_vec());
        self.audio.play_at(Sound::BlockPlace(Material::Wood), listener, right, aim);
        true
    }

    pub(super) fn attack_boat(&mut self, eye: Vec3, dir: Vec3) -> bool {
        if self.boats.boats().is_empty() || self.boats.ridden().is_some() {
            return false;
        }
        let Some(id) = self.boats.target(&self.world, eye, dir, 3.8) else { return false };
        // Não atingir o bloco atrás do barco durante o intervalo entre golpes.
        self.breaking.reset();
        if self.break_cooldown > 0.0 { return true; }
        let damage = attack_damage(self.held_stack(), &self.items)
            + self.survival.effects.attack_bonus();
        #[cfg(all(test,feature="qa-vehicle-names"))]
        if self.vehicle_name_session.is_some()&&self.survival.mode==GameMode::Survival
            &&self.drops.len()>=crate::drops::DROP_ARCHIVE_LIMIT{return true;}
        #[cfg(all(test,feature="qa-vehicle-names"))]
        let named_hit=self.vehicle_name_session.as_mut().map(|session|session.ledger.hit_boat(self.world.dimension,&mut self.boats,id,damage,self.survival.mode.is_creative(),&self.items));
        #[cfg(not(all(test,feature="qa-vehicle-names")))]
        let named_hit:Option<(crate::boat::BoatHit,Option<ItemStack>)>=None;
        let scoped=named_hit.is_some();
        let (hit,qa_drop)=named_hit.unwrap_or_else(||(self.boats.hit(id, damage, self.survival.mode.is_creative()),None));
        self.break_cooldown = 0.25;
        let crate::boat::BoatHit::Broken(removed) = hit else { return true };
        let pos = removed.pos + Vec3::new(0.0, 0.45, 0.0);
        let (listener, right) = (self.player.eye(), self.right_vec());
        self.audio.play_at(Sound::BlockBreak(Material::Wood), listener, right, pos);
        if self.survival.mode == GameMode::Survival {
            let stack=if scoped{qa_drop.expect("QA survival boat recovery")}else{ItemStack::new(&self.items, ITEM_OAK_BOAT, 1)};
            self.drops.push(DroppedItem::new(stack, pos, Vec3::ZERO));
        }
        true
    }

    fn apply_boat_seat(&mut self) -> bool {
        self.player.seated = self.boats.ridden().is_some();
        let Some(pos) = self.boats.rider_position() else { return false };
        self.apply_vehicle_seat(pos);
        true
    }

    pub(super) fn apply_vehicle_seat(&mut self, pos: Vec3) {
        self.player.seated = true;
        self.player.pos = pos;
        self.player.vel = Vec3::ZERO;
        self.player.knockback = Vec3::ZERO;
        self.player.on_ground = false;
        self.player.on_ladder = false;
        self.player.sprinting = false;
        self.player.flying = false;
        self.player.gliding = false;
        self.player.rocket_timer = 0.0;
        let body = self.world.get_block(pos.block_pos());
        self.player.in_water = crate::block::is_water(body);
        self.player.in_lava = crate::block::is_lava(body);
        self.player.head_in_water = crate::block::is_water(self.world.get_block(self.player.eye().block_pos()));
        self.fall_peak_y = pos.y;
    }

    pub(super) fn update_boats(&mut self, dt: f32) -> bool {
        if self.boats.boats().is_empty() { return false; }
        let steer = self.boats.ridden().is_some() && self.grabbed && !self.ui_open;
        if steer && sneak_pressed(self.mod_keys()) {
            if let Some(pos) = self.boats.disembark_facing(&self.world, self.player.yaw) {
                self.player.pos = pos;
                self.player.vel = Vec3::ZERO;
                self.fall_peak_y = pos.y;
                self.player.seated = false;
            }
        }
        let wish = if steer {
            let axis = |a, b| i8::from(self.keys.contains(&a)) as f32 - i8::from(self.keys.contains(&b)) as f32;
            Vec3::new(axis(KeyCode::KeyD, KeyCode::KeyA), 0.0, axis(KeyCode::KeyW, KeyCode::KeyS))
        } else { Vec3::ZERO };
        self.boats.tick(&self.world, self.player.pos, wish, dt);
        self.apply_boat_seat()
    }

    pub(super) fn detach_vehicle(&mut self) {
        self.boats.detach();
        self.carts.detach();
        self.horses.detach();
        self.detach_pig();
        self.player.seated = false;
    }

    pub(super) fn boat_vertices(&self, out: &mut Vec<GpuVertex>) {
        let plank = crate::texture::TILE_PLANKS;
        for boat in self.boats.boats() {
            let pos = boat.record.pos;
            let delta = pos - self.player.pos;
            if delta.dot(delta) > 5120.0 || !self.world.is_resident(pos.block_pos()) { continue; }
            let light = self.light_at(pos + Vec3::new(0.0, 0.52, 0.0));
            let mut part = |min: [f32; 3], max: [f32; 3], tint: [f32; 3]| {
                push_box(out, pos, Vec3::new(min[0], min[1], min[2]), Vec3::new(max[0], max[1], max[2]), boat.record.yaw, plank, plank, tint, light);
            };
            // Casco e assento próprios, de tábuas do atlas já montado.
            part([-0.57, 0.0, -0.60], [0.57, 0.14, 0.60], [0.88, 0.87, 0.85]);
            part([-0.66, 0.09, -0.64], [-0.53, 0.47, 0.64], [1.0; 3]);
            part([0.53, 0.09, -0.64], [0.66, 0.47, 0.64], [1.0; 3]);
            part([-0.53, 0.09, -0.67], [0.53, 0.47, -0.53], [1.0; 3]);
            part([-0.53, 0.09, 0.53], [0.53, 0.47, 0.67], [1.0; 3]);
            part([-0.53, 0.24, -0.15], [0.53, 0.31, 0.10], [1.04, 1.02, 0.99]);
            part([-0.86, 0.34, -0.16], [-0.57, 0.41, -0.06], [0.81, 0.77, 0.71]);
            part([0.57, 0.34, -0.16], [0.86, 0.41, -0.06], [0.81, 0.77, 0.71]);
        }
    }
}
