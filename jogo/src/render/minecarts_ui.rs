//! Entrada e desenho do carrinho comum; física fica em minecart.rs.
use super::*;
use crate::{audio::Material, item::ITEM_MINECART};

impl App {
    pub(super) fn use_cart(&mut self, eye: Vec3, dir: Vec3) -> bool {
        if self.carts.ridden().is_some() || self.boats.ridden().is_some() || self.horses.ridden().is_some() { return false; }
        if !sneak_pressed(self.mod_keys()) && !self.carts.carts().is_empty() {
            if let Some(id) = self.carts.target(&self.world, eye, dir, 4.0) {
                if self.carts.board(&self.world, id, self.player.pos) {
                    if let Some(pos) = self.carts.rider_position() {
                        self.apply_vehicle_seat(pos);
                    }
                }
                return true;
            }
        }
        if !self.held_stack().is_some_and(|s| s.item == ITEM_MINECART && s.count == 1) {
            return false;
        }
        let Some(hit) = crate::raycast::raycast_rail(&self.world, eye, dir, 5.0) else { return false; };
        if !crate::block::is_rail(hit.id){return false;}
        #[cfg(all(test,feature="qa-vehicle-names"))]
        let named_place=self.vehicle_name_session.as_mut().map(|session|session.ledger.place_cart(&self.world,&mut self.carts,&mut self.survival.inventory,self.survival.mode.is_creative(),hit.block,self.player.yaw,&self.items));
        #[cfg(not(all(test,feature="qa-vehicle-names")))]
        let named_place:Option<Option<crate::minecart::CartId>>=None;
        if let Some(placed)=named_place{
            if placed.is_none(){return false;}
        }else{
            if self.carts.place(&self.world, hit.block, self.player.yaw).is_none(){return false;}
            if self.survival.mode == GameMode::Survival {
                let slot = self.survival.inventory.selected;
                self.survival.inventory.consume_from(slot, 1);
            }
        }
        self.play_at_block(Sound::BlockPlace(Material::Metal), hit.block);
        true
    }

    pub(super) fn attack_cart(&mut self, eye: Vec3, dir: Vec3) -> bool {
        if self.carts.carts().is_empty() || self.carts.ridden().is_some()
            || self.boats.ridden().is_some() || self.break_cooldown > 0.0
        { return false; }
        let Some(id) = self.carts.target(&self.world, eye, dir, 3.8) else { return false; };
        #[cfg(all(test,feature="qa-vehicle-names"))]
        if self.vehicle_name_session.is_some()&&self.survival.mode==GameMode::Survival
            &&self.drops.len()>=crate::drops::DROP_ARCHIVE_LIMIT{return true;}
        #[cfg(all(test,feature="qa-vehicle-names"))]
        let named_hit=self.vehicle_name_session.as_mut().map(|session|session.ledger.break_cart(self.world.dimension,&mut self.carts,id,self.survival.mode.is_creative(),&self.items));
        #[cfg(not(all(test,feature="qa-vehicle-names")))]
        let named_hit:Option<Option<(crate::minecart::CartRecord,Option<ItemStack>)>>=None;
        let scoped=named_hit.is_some();
        let result=named_hit.unwrap_or_else(||self.carts.remove(id).map(|row|(row,None)));
        let Some((removed,qa_drop))=result else {return true;};
        self.break_cooldown = 0.25;
        self.breaking.reset();
        let pos = removed.pos + Vec3::new(0.0, 0.41, 0.0);
        let (listener, right) = (self.player.eye(), self.right_vec());
        self.audio.play_at(Sound::BlockBreak(Material::Metal), listener, right, pos);
        if self.survival.mode == GameMode::Survival {
            let stack=if scoped{qa_drop.expect("QA survival cart recovery")}else{ItemStack::new(&self.items, ITEM_MINECART, 1)};
            self.drops.push(DroppedItem::new(stack, pos, Vec3::ZERO));
        }
        true
    }

    pub(super) fn update_carts(&mut self, dt: f32) -> bool {
        if self.carts.carts().is_empty() { return false; }
        let steering = self.carts.ridden().is_some() && self.grabbed && !self.ui_open;
        if steering && sneak_pressed(self.mod_keys()) {
            if let Some(pos) = self.carts.disembark(&self.world) {
                self.player.pos = pos;
                self.player.vel = Vec3::ZERO;
                self.fall_peak_y = pos.y;
                self.player.seated = false;
            }
        }
        let input = if steering {
            i8::from(self.keys.contains(&KeyCode::KeyW)) as f32
                - i8::from(self.keys.contains(&KeyCode::KeyS)) as f32
        } else { 0.0 };
        self.carts.tick(&self.world, self.player.pos, input, dt);
        if let Some(pos) = self.carts.take_safe_ejection() {
            self.player.pos = pos;
            self.player.vel = Vec3::ZERO;
            self.fall_peak_y = pos.y;
            self.player.seated = false;
            // Não reaproveita o input que estava dirigido ao carrinho.
            return true;
        }
        if let Some(pos) = self.carts.rider_position() {
            self.apply_vehicle_seat(pos);
            true
        } else {
            false
        }
    }

    pub(super) fn cart_vertices(&self, out: &mut Vec<GpuVertex>) {
        let iron = crate::texture::TILE_IRON_BLOCK;
        for cart in self.carts.carts() {
            let pos = cart.record.pos;
            let delta = pos - self.player.pos;
            if delta.dot(delta) > 5120.0 || !self.world.is_resident(pos.block_pos()) { continue; }
            let light = self.light_at(pos + Vec3::new(0.0, 0.62, 0.0));
            let pitch = cart.visual_pitch();
            let mut part = |min: [f32; 3], max: [f32; 3], tint: [f32; 3]| {
                let min = Vec3::new(min[0], min[1], min[2]);
                let max = Vec3::new(max[0], max[1], max[2]);
                if pitch == 0.0 {
                    push_box(out, pos, min, max, cart.record.yaw, iron, iron, tint, light);
                } else {
                    push_box_rot(out, pos, min, max, cart.record.yaw, pitch, 0.0, iron, iron, tint, light);
                }
            };
            part([-0.45, 0.08, -0.45], [0.45, 0.19, 0.45], [0.72, 0.74, 0.77]);
            part([-0.48, 0.16, -0.48], [-0.36, 0.55, 0.48], [0.86, 0.87, 0.91]);
            part([0.36, 0.16, -0.48], [0.48, 0.55, 0.48], [0.86, 0.87, 0.91]);
            part([-0.36, 0.16, -0.48], [0.36, 0.55, -0.36], [0.91, 0.93, 0.94]);
            part([-0.36, 0.16, 0.36], [0.36, 0.55, 0.48], [0.91, 0.93, 0.94]);
            for x in [-0.43, 0.43] { for z in [-0.29, 0.29] {
                part([x - 0.055, -0.025, z - 0.095], [x + 0.055, 0.155, z + 0.095],
                     [0.39, 0.42, 0.44]);
            }}
        }
    }
}
