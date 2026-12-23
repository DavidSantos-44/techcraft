//! Modelo voxel original para o bacalhau e interações do balde.
use super::*;
use crate::item::ITEM_COD;

impl App {
    pub(super) fn capture_cod(&mut self) -> bool {
        let eye = self.player.eye();
        let aim = self.player.look_dir();
        let Some(result)=self.cod.capture_selected_mode(&self.world,&mut self.survival.inventory,&self.items,eye,aim,self.survival.mode)else{return false;};
        if let Some(stack)=result.overflow{self.drop_stack(stack,0.0);}
        self.observe_qa_advancement(crate::advancement::Event::FilledCodBucket);
        true
    }

    pub(super) fn release_cod(&mut self, hit: Option<crate::raycast::RayHit>) -> bool {
        let target = self.bucket_aimed_source().map(|source| source.pos)
            .or_else(|| hit.map(|h| h.place_pos()));
        let Some(pos) = target else { return false; };
        let Some(result) = self.cod.release_selected_mode(&mut self.world,&mut self.survival.inventory,&self.items,pos,self.survival.mode)
        else { return false; };
        if result.evaporated {self.play_at_block(Sound::WaterEvaporate,pos);}
        if let Some(p) = result.changed {
            self.queue_affected(p);
            self.fluids.notify(p);
            self.redstone.notify(p);
        }
        true
    }

    pub(super) fn attack_cod(&mut self, eye:Vec3, dir:Vec3)->bool {
        if self.break_cooldown>0.0 { return false; }
        let Some(id) = self.cod.target(&self.world,eye,dir,3.8) else {return false;};
        let damage = if self.survival.mode.is_creative() {u8::MAX} else {
            (attack_damage(self.held_stack(),&self.items)+self.survival.effects.attack_bonus())
                .max(0.0).ceil() as u8
        };
        if let Some(dead) = self.cod.hurt(id,damage) {
            self.drop_cod(dead);
        }
        if self.survival.mode == GameMode::Survival {
            damage_held_tool(&mut self.survival,&self.items);
            self.survival.add_exhaustion(0.1);
        }
        self.break_cooldown=0.25;
        self.breaking.reset();
        true
    }

    fn drop_cod(&mut self,fish:crate::cod::CodRecord) {
        if self.survival.mode==GameMode::Survival {
            self.drops.push(DroppedItem::new(ItemStack::new(&self.items,ITEM_COD,1),fish.pos,Vec3::ZERO));
        }
    }

    pub(super) fn update_cod(&mut self,dt:f32) {
        for dead in self.cod.tick(&self.world,self.player.pos,dt) {
            self.drop_cod(dead);
        }
    }

    pub(super) fn cod_vertices(&self,out:&mut Vec<GpuVertex>,time:f32) {
        let tile=crate::texture::TILE_WOOL;
        for fish in self.cod.records() {
            let d=fish.pos-self.player.pos;
            if fish.health==0 || d.dot(d)>1600.0 || !self.world.is_resident(fish.pos.block_pos()) {continue;}
            let light=self.light_at(fish.pos+Vec3::new(0.0,0.14,0.0));
            let mut part=|a:[f32;3],b:[f32;3],color:[f32;3]| {
                push_box(out,fish.pos,Vec3::new(a[0],a[1],a[2]),Vec3::new(b[0],b[1],b[2]),fish.yaw,tile,tile,color,light);
            };
            part([-0.098,0.032,-0.19],[0.098,0.217,0.158],[0.56,0.50,0.36]);
            part([-0.074,0.058,-0.255],[0.074,0.180,-0.142],[0.62,0.55,0.39]);
            part([-0.074,0.027,-0.15],[0.074,0.082,0.122],[0.73,0.70,0.56]);
            part([-0.023,0.181,-0.048],[0.023,0.264,0.12],[0.42,0.43,0.33]);
            part([-0.081,0.141,-0.205],[-0.069,0.171,-0.174],[0.082,0.081,0.064]);
            part([0.069,0.141,-0.205],[0.081,0.171,-0.174],[0.082,0.081,0.064]);
            let (s,c)=fish.yaw.sin_cos();
            let tail=fish.pos+Vec3::new(s*0.15,0.115,c*0.15);
            let wag=(time*7.0+(fish.id%31)as f32).sin()*0.35;
            push_box(out,tail,Vec3::new(-0.028,-0.07,0.0),Vec3::new(0.028,0.078,0.15),fish.yaw+wag,tile,tile,[0.42,0.40,0.29],light);
        }
    }
}
