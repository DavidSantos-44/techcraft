//! Silhueta original do cavalo. O atlas usa a textura neutra já disponível.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct HorseDrawPose {
    pub pos: Vec3,
    pub yaw: f32,
    pub stride: f32,
    pub stride_amount: f32,
    pub coat: u8,
    pub markings: u8,
    pub saddled: bool,
}

pub(super) fn draw_horse(out: &mut Vec<GpuVertex>, pose: HorseDrawPose, light: [f32; 2]) {
    // Espinha frente -Z, tal como os demais veículos. Pele neutra
    // recebe cores próprias; não importa nem distribui modelo de mob.
    const COATS: [[f32; 3]; 7] = [
        [0.90,0.87,0.80], [0.80,0.67,0.46], [0.65,0.30,0.18],
        [0.51,0.31,0.20], [0.33,0.20,0.14], [0.56,0.55,0.51], [0.22,0.20,0.19],
    ];
    let tile = crate::texture::TILE_WOOL;
    let coat = COATS[usize::from(pose.coat) % COATS.len()];
    let shade = |scale: f32| coat.map(|c| c*scale);
    let pale = [0.91,0.89,0.83];
    let (sy, cy) = pose.yaw.sin_cos();
    let pivot = |x: f32, y: f32, z: f32| pose.pos + Vec3::new(x*cy+z*sy, y, -x*sy+z*cy);
    let mut box_at = |min: [f32;3], max: [f32;3], tint: [f32;3]| {
        push_box(out, pose.pos, Vec3::new(min[0],min[1],min[2]), Vec3::new(max[0],max[1],max[2]), pose.yaw,tile,tile,tint,light);
    };
    box_at([-0.35,0.65,-0.49], [0.35,1.26,0.59], coat);
    box_at([-0.33,0.72,0.35], [0.33,1.29,0.66], shade(0.95));
    box_at([-0.19,0.99,-0.64], [0.19,1.64,-0.32], coat);
    box_at([-0.18,1.36,-0.86], [0.18,1.67,-0.51], shade(1.05));
    box_at([-0.15,1.32,-0.96], [0.15,1.49,-0.68], shade(0.76));
    box_at([-0.10,1.27,-0.37], [0.10,1.68,-0.27], shade(0.53));
    for x in [-0.115,0.115] {
        box_at([x-0.056,1.62,-0.60], [x+0.056,1.83,-0.48], shade(0.88));
    }
    for x in [-0.176,0.176] {
        box_at([x-0.009,1.509,-0.728], [x+0.009,1.573,-0.674], [0.055,0.046,0.041]);
    }
    if pose.markings == 2 {
        box_at([-0.056,1.52,-0.868], [0.056,1.665,-0.857], pale);
    } else if matches!(pose.markings, 3|4) {
        let color = if pose.markings == 3 { pale } else { shade(0.53) };
        box_at([0.344,0.83,0.02], [0.356,1.02,0.25], color);
        box_at([-0.356,0.92,-0.24], [-0.344,1.07,0.02], color);
    }
    if pose.saddled {
        box_at([-0.38,1.22,-0.15], [0.38,1.34,0.31], [0.39,0.19,0.10]);
        box_at([-0.39,0.78,0.00], [-0.33,1.25,0.09], [0.28,0.14,0.08]);
        box_at([0.33,0.78,0.00], [0.39,1.25,0.09], [0.28,0.14,0.08]);
    }

    let stride = pose.stride.sin()*pose.stride_amount.clamp(0.0,0.56);
    for (i,(x,z)) in [(-0.235,-0.34),(0.235,-0.34),(-0.235,0.42),(0.235,0.42)].into_iter().enumerate() {
        let pitch = if matches!(i,0|3) { stride } else { -stride };
        let ankle = if pose.markings == 1 { pale } else { shade(0.72) };
        let root = pivot(x,0.73,z);
        for (min, max, tint) in [
            (Vec3::new(-0.10,-0.47,-0.11),Vec3::new(0.10,0.02,0.11),coat),
            (Vec3::new(-0.079,-0.65,-0.085),Vec3::new(0.079,-0.44,0.085),ankle),
            (Vec3::new(-0.105,-0.73,-0.125),Vec3::new(0.105,-0.62,0.087),[0.22,0.19,0.16]),
        ] {
            push_box_rot(out,root,min,max,pose.yaw,pitch,0.0,tile,tile,tint,light);
        }
    }
    push_box_rot(out,pivot(0.0,1.19,0.61),Vec3::new(-0.075,-0.64,-0.05),Vec3::new(0.075,0.09,0.10),pose.yaw,-0.27,0.0,tile,tile,shade(0.50),light);
}

impl App {
    pub(super) fn use_horse(&mut self, eye: Vec3, dir: Vec3) -> bool {
        if self.horses.ridden().is_some() || self.boats.ridden().is_some() || self.carts.ridden().is_some() {
            return false;
        }
        let held = self.held_stack();
        let saddle = held.is_some_and(|stack| stack.item == crate::item::ITEM_SADDLE);
        let food = held.filter(|stack| crate::horse::HorseFleet::accepts_food(stack.item));
        if held.is_some() && !saddle && food.is_none() { return false; }
        let Some(id) = self.horses.target(&self.world, eye, dir, 4.0) else { return false; };
        if let Some(food) = food {
            if self.horses.feed(id, food.item) && self.survival.mode == GameMode::Survival {
                self.survival.inventory.consume_from(self.survival.inventory.selected, 1);
            }
            return true;
        }
        if saddle {
            if self.horses.equip_saddle(id) && self.survival.mode == GameMode::Survival {
                self.survival.inventory.consume_from(self.survival.inventory.selected, 1);
            }
            return true;
        }
        if sneak_pressed(self.mod_keys()) { return false; }
        if self.horses.board(&self.world, id, self.player.pos) {
            if let Some(seat) = self.horses.rider_position() { self.apply_vehicle_seat(seat); }
        }
        true
    }

    pub(super) fn attack_horse(&mut self, eye: Vec3, dir: Vec3) -> bool {
        if self.horses.ridden().is_some() || self.break_cooldown > 0.0 { return false; }
        let Some(id) = self.horses.target(&self.world, eye, dir, 3.8) else { return false; };
        let pos = self.horses.records().iter().find(|h| h.id == id).map(|h| h.pos);
        let damage = if self.survival.mode.is_creative() { u8::MAX } else {
            (attack_damage(self.held_stack(), &self.items)
                + self.survival.effects.attack_bonus()).max(0.0).ceil() as u8
        };
        let saddle = self.horses.hurt(id, damage);
        self.break_cooldown = 0.25;
        self.breaking.reset();
        if self.survival.mode == GameMode::Survival {
            damage_held_tool(&mut self.survival, &self.items);
            self.survival.add_exhaustion(0.1);
            if saddle {
                if let Some(pos) = pos {
                    self.drops.push(DroppedItem::new(ItemStack::new(&self.items,crate::item::ITEM_SADDLE,1),pos+Vec3::new(0.0,0.45,0.0),Vec3::ZERO));
                }
            }
        }
        true
    }

    pub(super) fn update_horses(&mut self, dt: f32) -> bool {
        use crate::horse::{RidingEvent, RidingInput};
        self.horses.wander_near(&self.world, self.player.pos, dt);
        if self.horses.ridden().is_none() { return false; }
        let steer = self.grabbed && !self.ui_open;
        if steer && sneak_pressed(self.mod_keys()) {
            if let Some(pos) = self.horses.disembark(&self.world) {
                self.leave_horse(pos);
                return true;
            }
        }
        let axis = |a,b| if steer { i8::from(self.keys.contains(&a)) as f32-i8::from(self.keys.contains(&b)) as f32 } else { 0.0 };
        let action = RidingInput {
            forward: axis(KeyCode::KeyW,KeyCode::KeyS),
            side: axis(KeyCode::KeyD,KeyCode::KeyA),
            yaw: self.player.yaw,
            jump: steer && self.keys.contains(&KeyCode::Space),
        };
        match self.horses.tick(&self.world,action,dt) {
            RidingEvent::Bucked(pos) => { self.leave_horse(pos); return true; }
            RidingEvent::Tamed => {
                if let Some(seat) = self.horses.rider_position() {
                    self.particles.burst_hearts(seat,crate::anim::HeartBurst::Fed);
                }
                println!("Cavalo domesticado.");
            }
            RidingEvent::None => {}
        }
        if let Some(seat) = self.horses.rider_position() {
            self.apply_vehicle_seat(seat);
            true
        } else {
            self.player.seated = false;
            false
        }
    }

    fn leave_horse(&mut self,pos:Vec3) {
        self.player.pos = pos;
        self.player.vel = Vec3::ZERO;
        self.player.seated = false;
        self.fall_peak_y = pos.y;
    }

    pub(super) fn horse_vertices(&self,out:&mut Vec<GpuVertex>) {
        for horse in self.horses.records() {
            if horse.health == 0 { continue; }
            let delta = horse.pos-self.player.pos;
            if delta.dot(delta) > 4096.0 || !self.world.is_resident(horse.pos.block_pos()) { continue; }
            let (stride,stride_amount) = self.horses.visual_stride(horse.id);
            let pose = HorseDrawPose {
                pos: horse.pos, yaw: horse.yaw, stride, stride_amount,
                coat: (horse.id%7) as u8, markings: ((horse.id>>12)%5) as u8, saddled: horse.saddled,
            };
            draw_horse(out,pose,self.light_at(horse.pos+Vec3::new(0.0,1.1,0.0)));
        }
    }
}
