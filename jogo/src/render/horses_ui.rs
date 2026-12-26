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
    pub armor: Option<crate::horse::HorseArmor>,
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
    if let Some(armor) = pose.armor {
        use crate::horse::HorseArmor::*;
        let tint = match armor {
            Leather => [0.61, 0.43, 0.25], Iron => [0.82, 0.84, 0.84],
            Gold => [0.88, 0.69, 0.22], Diamond => [0.33, 0.83, 0.81],
        };
        // Placas não coplanares e sem cobrir a sela.
        box_at([-0.369,0.83,-0.462], [-0.348,1.23,0.44], tint);
        box_at([0.348,0.83,-0.462], [0.369,1.23,0.44], tint);
        box_at([-0.202,1.19,-0.678], [0.202,1.46,-0.638], tint);
        box_at([-0.191,1.66,-0.845], [0.191,1.71,-0.532], tint);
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
        #[cfg(feature="qa-horse-life-native")]
        if let Some(stack)=held{
            use crate::{horse_breeding::Food,item::*};
            let food=match stack.item{
                ITEM_WHEAT=>Some(Food::Wheat),ITEM_SUGAR=>Some(Food::Sugar),ITEM_APPLE=>Some(Food::Apple),
                ITEM_GOLDEN_CARROT=>Some(Food::GoldenCarrot),ITEM_GOLDEN_APPLE=>Some(Food::GoldenApple),
                ITEM_ENCHANTED_GOLDEN_APPLE=>Some(Food::EnchantedGoldenApple),
                #[cfg(feature="qa-hay-native")] crate::hay_native::ITEM=>Some(Food::Hay),
                _=>None,
            };
            if let Some(food)=food{
                if let Some(id)=self.horses.target(&self.world,eye,dir,4.){
                    let creative=self.survival.mode.is_creative();let slot=self.survival.inventory.selected;
                    let inventory=&mut self.survival.inventory;
                    if self.horses.feed_native(id,food,||creative||inventory.consume_from(slot,1)){
                        return true;
                    }
                }
            }
        }
        #[cfg(feature="qa-equine-cargo-app")]
        if !sneak_pressed(self.mod_keys())&&held.is_some_and(|s|s.item==crate::item::ITEM_CHEST){
            if let Some(id)=self.horses.target(&self.world,eye,dir,4.){
                if self.horses.equine(id).is_some(){
                    let creative=self.survival.mode.is_creative();let slot=self.survival.inventory.selected;
                    let _=self.horses.attach_equine_chest(id,&mut self.survival.inventory.slots[slot],creative,&self.items);
                    return true;
                }
            }
        }
        let saddle = held.is_some_and(|stack| stack.item == crate::item::ITEM_SADDLE);
        let armor = held.and_then(|stack| crate::horse::HorseArmor::from_item(stack.item));
        let sneaking = sneak_pressed(self.mod_keys());
        if !sneaking && held.is_some() && !saddle && armor.is_none() { return false; }
        let Some(id) = self.horses.target(&self.world, eye, dir, 4.0) else { return false; };
        if sneaking && self.open_horse_equipment(id) { return true; }
        if held.is_some() && !saddle && armor.is_none() { return false; }
        if let (Some(armor), Some(stack)) = (armor, held) {
            // A primeira versão não descarta metadados da bigorna.
            // Itens modificados ficam na mão, sem equipar nem consumir.
            if stack == ItemStack::new(&self.items, armor.item(), 1)
                && self.horses.equip_armor(id, armor) && self.survival.mode == GameMode::Survival
            {
                let slot = self.survival.inventory.selected;
                let consumed = self.survival.inventory.consume_from(slot, 1);
                debug_assert!(consumed);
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
        let creative = self.survival.mode.is_creative();
        let damage = if creative { 255. } else {
            (attack_damage(self.held_stack(), &self.items) + self.survival.effects.attack_bonus()).max(0.)
        };
        let death = self.horses.hurt(id, damage, creative);
        self.break_cooldown = 0.25;
        self.breaking.reset();
        #[cfg(feature="qa-equine-cargo-app")]
        if self.horses.equine(id).is_some(){
            if self.survival.mode==GameMode::Survival{damage_held_tool(&mut self.survival,&self.items);self.survival.add_exhaustion(0.1);}
            if let Some(death)=death{
                let pos=death.pos+Vec3::new(0.,0.45,0.);
                if death.saddle{self.drops.push(DroppedItem::new(ItemStack::new(&self.items,crate::item::ITEM_SADDLE,1),pos,Vec3::ZERO));}
                match self.horses.collect_equine_dead_cargo(id,&self.items){
                    Ok(items)=>for item in items{self.drops.push(DroppedItem::new(item,pos,Vec3::ZERO));},
                    Err(e)=>crate::diag::warn(&format!("cargo do equino não coletado: {e:?}")),
                }
            }
            return true;
        }
        if self.survival.mode == GameMode::Survival {
            damage_held_tool(&mut self.survival, &self.items);
            self.survival.add_exhaustion(0.1);
            if let Some(death) = death {
                let pos = death.pos + Vec3::new(0., 0.45, 0.);
                let items = [
                    death.saddle.then_some(crate::item::ITEM_SADDLE),
                    death.armor.map(crate::horse::HorseArmor::item),
                ];
                for item in items.into_iter().flatten() {
                    self.drops.push(DroppedItem::new(ItemStack::new(&self.items, item, 1), pos, Vec3::ZERO));
                }
            }
        }
        true
    }

    pub(super) fn update_horses(&mut self, dt: f32) -> bool {
        use crate::horse::{RidingEvent, RidingInput};
        #[cfg(all(feature="qa-horse-life-native",not(feature="qa-horse-birth-native")))]
        {
            let world=&self.world;let streamer=&self.streamer;
            self.horses.advance_native_life(dt,|p|world.is_resident(p.block_pos())&&{
                let pos=p.block_pos();streamer.is_active(ChunkPos::from_world(pos.x,pos.z))
            });
        }
        #[cfg(feature="qa-horse-birth-native")]
        {
            let world=&self.world;let streamer=&self.streamer;
            // At most CAP/2 births in two ticks. Current common game
            // has the loot rule on; the core also models off.
            let slots=crate::drops::XP_ORB_ARCHIVE_LIMIT.saturating_sub(self.orbs.len()).min(crate::horse::CAP/2);
            let slots=if self.horses.native_love_pair_possible()&&self.orbs.try_reserve(slots).is_ok(){slots}else{0};
            let births=self.horses.advance_native_births(dt,world,|p|world.is_resident(p.block_pos())&&{
                let pos=p.block_pos();streamer.is_active(ChunkPos::from_world(pos.x,pos.z))
            },true,slots);
            for birth in births{
                if birth.xp>0{self.orbs.push(XpOrb::new(u32::from(birth.xp),birth.pos));}
                self.particles.burst_hearts(birth.pos+Vec3::new(0.,0.6,0.),crate::anim::HeartBurst::Birth);
                let child="minecraft:horse";
                #[cfg(feature="qa-equine-birth-native")] let child=match self.horses.equine(birth.id).map(|v|v.species()){
                    Some(crate::equine_cargo::Species::Donkey)=>"minecraft:donkey",
                    Some(crate::equine_cargo::Species::Mule)=>"minecraft:mule",
                    _=>child,
                };
                self.observe_qa_advancement(crate::advancement::Event::BredAnimal{child});
            }
        }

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
        #[cfg(feature="visual-cavalo-astra")]
        let before=self.horses.ridden();
        let event=self.horses.tick(&self.world,action,dt);
        #[cfg(feature="visual-cavalo-astra")]
        if !matches!(event,RidingEvent::None) {
            self.alazao.get_mut().rear(before,self.start.elapsed().as_secs_f32());
        }
        match event {
            RidingEvent::Bucked(pos) => { self.leave_horse(pos); return true; }
            RidingEvent::Tamed => {
                self.observe_qa_advancement(crate::advancement::Event::TamedAnimal);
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

    pub(super) fn horse_vertices(&self,out:&mut Vec<GpuVertex>,_time:f32,_view:Option<&Frustum>) {
        #[cfg(feature="visual-cavalo-astra")]
        if self.gfx.is_some(){
            let mut frame=self.alazao.borrow_mut();
            let gallery=cfg!(feature="qa-alazao-foal-gallery")&&self.base_seed==7
                &&self.world.dimension==Dimension::Overworld
                &&self.current_world.as_ref().is_some_and(|w|w.slug=="astra-cavalos");
            for (i,h) in self.horses.records().iter().enumerate(){
                let d=(self.player.pos-h.pos).length();
                if d>64. || !self.world.is_resident(h.pos.block_pos()) {continue;}
                if _view.is_some_and(|v|outside_entity_sides(v,h.pos+Vec3::new(0.,1.1,0.),2.4)){continue;}
                #[cfg(feature="qa-equine-visual")]
                if let Some(v)=self.horses.equine(h.id){
                    let scale=self.horses.native_visual(h.id).map_or(1.,|n|n.0);
                    let (stride,amount)=self.horses.visual_stride(h.id);
                    let start=self.gfx.as_ref().and_then(|g|g.equine_atlas_start);
                    equine_visual::vertices(out,h,v.species(),v.slots().is_some(),scale,stride,amount,start,self.light_at(h.pos+Vec3::new(0.,0.8,0.)));
                    continue;
                }
                #[cfg(feature="qa-horse-body-native")]
                let native=self.horses.native_visual(h.id);
                #[cfg(not(feature="qa-horse-body-native"))]
                let native=None;
                frame.add_with_native(i,h,d,_time,self.horses.ridden()==Some(h.id),self.light_at(h.pos+Vec3::new(0.,1.1,0.)),gallery,native);
            }
            return;
        }
        for horse in self.horses.records() {
            if horse.health == 0. { continue; }
            let delta = horse.pos-self.player.pos;
            if delta.dot(delta) > 4096.0 || !self.world.is_resident(horse.pos.block_pos()) { continue; }
            let (stride,stride_amount) = self.horses.visual_stride(horse.id);
            #[cfg(feature="qa-equine-visual")]
            if let Some(v)=self.horses.equine(horse.id){
                let scale=self.horses.native_visual(horse.id).map_or(1.,|n|n.0);
                equine_visual::vertices(out,horse,v.species(),v.slots().is_some(),scale,stride,stride_amount,None,self.light_at(horse.pos+Vec3::new(0.,0.8,0.)));continue;
            }
            #[allow(unused_mut)] let mut pose = HorseDrawPose {
                pos: horse.pos, yaw: horse.yaw, stride, stride_amount,
                coat: (horse.id%7) as u8, markings: ((horse.id>>12)%5) as u8, saddled: horse.saddled, armor: horse.armor,
            };
            #[cfg(feature="qa-horse-body-native")]
            let native=self.horses.native_visual(horse.id);
            #[cfg(feature="qa-horse-body-native")]
            if let Some((_,coat,marks))=native {pose.coat=[0,1,2,3,6,5,4][usize::from(coat)];pose.markings=marks;}
            #[cfg(feature="qa-horse-body-native")]
            let start=out.len();
            draw_horse(out,pose,self.light_at(horse.pos+Vec3::new(0.0,1.1,0.0)));
            #[cfg(feature="qa-horse-body-native")]
            if let Some((scale,_,_))=native{
                for v in &mut out[start..]{
                    let p=Vec3::new(v.position[0],v.position[1],v.position[2]);
                    let q=horse.pos+(p-horse.pos)*scale;v.position=[q.x,q.y,q.z];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests_horse_armor {
    use super::*;
    use crate::horse::{HorseArmor, HorseRecord};
    use crate::item::{ITEM_DIAMOND_HORSE_ARMOR, ITEM_DIAMOND_SWORD, ITEM_IRON_HORSE_ARMOR, ITEM_SADDLE};

    #[test]
    fn armadura_de_cavalo_clique_salvar_reabrir_e_recuperar_no_chao() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.world = World::new(13);
        app.base_seed = 13;
        app.inactive.clear();
        let pos = Vec3::new(8.5, 160., 7.5);
        for x in 6..=10 { for z in 6..=11 {
            app.world.set_block(IVec3::new(x, 159, z), crate::block::STONE);
        }}
        let horse = HorseRecord { id: 20, pos, yaw: 0., temper: 100, tamed: true,
            saddled: true, health: 21., armor: None };
        assert!(app.horses.restore(&[horse]));
        app.player = Player::new(Vec3::new(8.5, 160., 10.5));
        app.player.yaw = 0.;
        app.player.pitch = -0.18;
        app.screen = ShellScreen::Playing;
        app.survival.mode = GameMode::Survival;
        let select = |app: &mut App, item| app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, item, 1));
        select(&mut app, ITEM_DIAMOND_HORSE_ARMOR);
        app.use_right(true);
        assert_eq!(app.horses.records()[0].armor, Some(HorseArmor::Diamond));
        assert!(app.held_stack().is_none());
        select(&mut app, ITEM_IRON_HORSE_ARMOR);
        app.use_right(true);
        assert_eq!(app.held_stack().unwrap().item, ITEM_IRON_HORSE_ARMOR);
        select(&mut app, ITEM_DIAMOND_SWORD);
        let eye = app.player.eye();
        let look = app.player.look_dir();
        assert!(app.attack_horse(eye, look));
        let after = app.horses.records()[0].health;
        assert!(after < 21. && after > 21. - attack_damage(app.held_stack(), &app.items));

        let dir = std::env::temp_dir().join(format!("tc-horse-armor-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let save_path = dir.join("mundo.dvxl");
        app.current_world = Some(crate::shell::WorldEntry {
            name: "QA armadura de cavalo".into(), slug: "qa-cavalo-armadura".into(),
            dir: dir.clone(), save_path: save_path.clone(), seed: None, mode: None,
            size_bytes: 0, modified_unix: None,
        });
        assert!(app.save_game());
        let mut reopened = App::build(AudioEngine::silent_for_test);
        reopened.load_save_from(&save_path).unwrap();
        assert_eq!(reopened.horses.records()[0], app.horses.records()[0]);
        for _ in 0..20 {
            if reopened.horses.records()[0].health <= 0. { break; }
            reopened.break_cooldown = 0.;
            assert!(reopened.attack_horse(eye, look));
        }
        assert_eq!(reopened.horses.records()[0].health, 0.);
        assert_eq!(reopened.horses.records()[0].armor, None);
        reopened.break_cooldown = 0.;
        assert!(!reopened.attack_horse(eye, look));
        assert_eq!(reopened.drops.iter().map(|d| d.stack.item).collect::<Vec<_>>(),
            [ITEM_SADDLE, ITEM_DIAMOND_HORSE_ARMOR]);
        reopened.current_world = app.current_world.clone();
        assert!(reopened.save_game());
        app.load_save_from(&save_path).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(app.drops.iter().map(|d| d.stack.item).collect::<Vec<_>>(),
            [ITEM_SADDLE, ITEM_DIAMOND_HORSE_ARMOR]);
        assert_eq!(app.horses.records()[0].health, 0.);
    }
}
