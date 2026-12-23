//! Modelo voxel original para o bacalhau e interações do balde.
use super::*;
use crate::cod::FishSpecies;

impl App {
    pub(super) fn capture_cod(&mut self) -> bool {
        let eye = self.player.eye();
        let aim = self.player.look_dir();
        let Some(result)=self.cod.capture_selected_mode(&self.world,&mut self.survival.inventory,&self.items,eye,aim,self.survival.mode)else{return false;};
        if let Some(stack)=result.overflow{self.drop_stack(stack,0.0);}
        self.observe_qa_advancement(crate::advancement::Event::FilledBucket(result.item));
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
            self.drops.push(DroppedItem::new(ItemStack::new(&self.items,fish.species.loot(),1),fish.pos,Vec3::ZERO));
        }
    }

    pub(super) fn update_cod(&mut self,dt:f32) {
        for dead in self.cod.tick(&self.world,self.player.pos,dt) {
            self.drop_cod(dead);
        }
    }

    pub(super) fn cod_vertices(&self,out:&mut Vec<GpuVertex>,time:f32) {
        let tile=crate::texture::TILE_WOOL;
        for (fish,wet) in self.cod.render_records() {
            let d=fish.pos-self.player.pos;
            if fish.health==0 || d.dot(d)>1600.0 || !self.world.is_resident(fish.pos.block_pos()) {continue;}
            let light=self.light_at(fish.pos+Vec3::new(0.0,0.14,0.0));
            if fish.species==FishSpecies::Salmon{
                self.boss_vertices(out,&crate::mob_model::salmon_parts(time*20.0,wet),fish.pos,fish.yaw,[1.;3],light);
                continue;
            }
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

#[cfg(test)]
#[test]
fn salmon_bucket_real_app_both_species_and_model(){
    use crate::{advancement::{Advancement,Catalog,split_qa_save},advancement_qa,save::PlayerSave,vanilla_data::TagBake,cod::{CodRecord,BucketFishHealth},item::{ITEM_COD_BUCKET,ITEM_SALMON_BUCKET,ITEM_WATER_BUCKET,ItemName}};
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-salmon-{}-{nonce}",std::process::id()));
    std::fs::create_dir(&root).unwrap();
    struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(root.clone());let seed=54;
    let mut world=World::new(seed);
    for x in 3..=13{for z in 3..=13{for y in 159..164{
        world.set_block_quiet(IVec3::new(x,y,z),if y==159{crate::block::STONE}else if y==160&&(5..=11).contains(&x)&&(4..=7).contains(&z){crate::block::WATER}else{crate::block::AIR});
    }}}
    let cod=CodRecord{species:FishSpecies::Cod,id:1,pos:Vec3::new(6.5,160.3,5.5),yaw:0.,health:2,name:ItemName::new("Nemo")};
    let salmon=CodRecord{species:FishSpecies::Salmon,id:2,pos:Vec3::new(10.5,160.3,5.5),yaw:0.,health:1,name:ItemName::new("Rio")};
    assert!(world.set_cod_records(&[cod,salmon]));
    let feet=Vec3::new(10.5,160.,9.5);
    let mut survival=SurvivalState::new();survival.mode=GameMode::Creative;
    let items=ItemRegistry::new();let water=ItemStack::new(&items,ITEM_WATER_BUCKET,1);survival.inventory.slots[0]=Some(water);
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA salmao e bacalhau",seed,GameMode::Creative.name()).unwrap();
    save::save_game(&world,&PlayerSave::new(feet,0.,0.,feet,survival),&Default::default(),&entry.save_path).unwrap();
    advancement_qa::sign_new(&root,&entry.save_path).unwrap();
    let catalog=||{
        let tags=TagBake::default();
        let make=|id:&str,item:&str|{let cond=format!(r#"{{"item":{{"items":"minecraft:{item}"}}}}"#);
            let json=format!(r#"{{"criteria":{{"a":{{"trigger":"minecraft:filled_bucket","conditions":{cond}}}}},"rewards":{{"experience":2}}}}"#);
            Advancement::from_local(id,json.as_bytes(),&tags,|_|None).unwrap()
        };
        Catalog::new(vec![make("husbandry/qa_cod","cod_bucket"),make("husbandry/qa_salmon","salmon_bucket")]).unwrap()
    };
    let mut app=App::build(AudioEngine::silent_for_test);
    app.advancement_scope=Some(root.clone());app.current_world=Some(entry.clone());app.load_save_from(&entry.save_path).unwrap();
    app.advancement_fixture=Some(catalog());app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;
    let aim=|app:&mut App,target:Vec3|{
        app.player=Player::new(Vec3::new(target.x,160.,8.5));let d=target+Vec3::new(0.,0.12,0.)-app.player.eye();
        app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    aim(&mut app,salmon.pos);assert!(app.use_bucket(None));assert_eq!(app.survival.inventory.held(),Some(water));
    assert_eq!(app.survival.experience.total,2);assert_eq!(app.cod.records().next(),Some(&cod));
    aim(&mut app,cod.pos);assert!(app.use_bucket(None));assert_eq!(app.survival.inventory.held(),Some(water));
    assert_eq!(app.survival.experience.total,4);assert!(app.cod.records().next().is_none());
    let salmon_bucket=app.survival.inventory.slots.iter().flatten().find(|s|s.item==ITEM_SALMON_BUCKET).copied().unwrap();
    let cod_bucket=app.survival.inventory.slots.iter().flatten().find(|s|s.item==ITEM_COD_BUCKET).copied().unwrap();
    assert_eq!(salmon_bucket.name,salmon.name);assert_eq!(salmon_bucket.fish_bucket_health,BucketFishHealth::new(1));
    assert_eq!(cod_bucket.name,cod.name);assert_eq!(cod_bucket.fish_bucket_health,BucketFishHealth::new(2));
    assert!(app.save_game());let (base,progress)=split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap();
    assert_eq!(save::save_version_of(&base),Some(save::SAVE_VERSION_FISH_SPECIES));assert_eq!(progress.obtained.len(),2);
    app.load_save_from(&entry.save_path).unwrap();app.eco=None;app.advancement_fixture=Some(catalog());
    app.survival.inventory.selected=app.survival.inventory.slots.iter().position(|s|*s==Some(salmon_bucket)).unwrap();
    aim(&mut app,salmon.pos);assert!(app.use_bucket(None));
    assert_eq!(app.survival.inventory.held(),Some(salmon_bucket));assert_eq!(app.cod.records().next().unwrap().species,FishSpecies::Salmon);
    assert!(app.save_game());app.load_save_from(&entry.save_path).unwrap();app.eco=None;
    let fish=app.cod.records().next().unwrap();assert_eq!(fish.name,salmon.name);assert_eq!(fish.health,1);assert_eq!(fish.species,FishSpecies::Salmon);
    let mut art=Vec::new();app.cod_vertices(&mut art,0.3);
    assert_eq!(art.len(),8*36);assert!(art.iter().all(|v|v.tile==crate::texture::TILE_SALMON_SHEET as u32));
    assert_eq!(app.survival.experience.total,4);
    println!("FISH_SALMON_APP_OK species=2 buckets=2 xp=4 creative=1 reopens=2 model_parts=8");
}

#[cfg(test)]
#[test]
#[ignore="requires disposable scene prepared by dot_qa_peixes"]
fn fish_prepared_scene_both_species_and_reopen(){
    use crate::{cod::{BucketFishHealth,FishSpecies},item::{ITEM_COD_BUCKET,ITEM_SALMON_BUCKET,ITEM_WATER_BUCKET}};
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_FISH_ROOT").unwrap());
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.slug=="qa-salmao-e-bacalhau").unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;
    app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    assert_eq!(app.cod.records().count(),2);
    let aim=|a:&mut App,kind:FishSpecies|{
        let fish=a.cod.records().find(|f|f.species==kind).unwrap();
        a.player.pos=Vec3::new(fish.pos.x,161.,8.5);
        let d=fish.pos+Vec3::new(0.,0.12,0.)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    for (slot,kind,item,h) in [(0,FishSpecies::Salmon,ITEM_SALMON_BUCKET,1),(1,FishSpecies::Cod,ITEM_COD_BUCKET,2)]{
        app.survival.inventory.selected=slot;assert_eq!(app.held_stack().unwrap().item,ITEM_WATER_BUCKET);
        aim(&mut app,kind);assert!(app.capture_cod());
        let s=app.held_stack().unwrap();assert_eq!(s.item,item);assert_eq!(s.fish_bucket_health,BucketFishHealth::new(h));assert!(s.name.is_some());
    }
    assert_eq!(app.cod.records().count(),0);assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);assert!(app.save_game());
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());
    assert_eq!(app.survival.inventory.slots[0].unwrap().item,ITEM_SALMON_BUCKET);assert_eq!(app.survival.inventory.slots[1].unwrap().item,ITEM_COD_BUCKET);
    for (slot,x) in [(0,10),(1,5)]{
        app.survival.inventory.selected=slot;app.player.pos=Vec3::new(x as f32+0.5,161.,8.5);
        let d=Vec3::new(x as f32+0.5,160.5,5.5)-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
        assert!(app.release_cod(None));assert_eq!(app.held_stack().unwrap().item,crate::item::ITEM_BUCKET);
    }
    assert!(app.save_game());app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    let records:Vec<_>=app.cod.records().collect();assert_eq!(records.len(),2);assert!(records.iter().all(|r|r.name.is_some()));
    assert!(records.iter().any(|r|r.species==FishSpecies::Salmon&&r.health==1));assert!(records.iter().any(|r|r.species==FishSpecies::Cod&&r.health==2));
    println!("GENERAL_FISH_PREPARED_APP_OK species=2 captures=2 releases=2 names=2 health=2 reopens=2 source_before_save_unchanged=1");
}
