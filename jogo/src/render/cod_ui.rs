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

    /// Publica p/ cada raposa o peixe caçável mais perto
    /// (bacalhau/salmão/tropical; baiacu não é presa).
    pub(super) fn publish_fox_fish(&mut self) {
        if !self.mobs.iter().any(|m| m.kind == MobKind::Fox && m.health > 0.0) {
            return;
        }
        let fish: Vec<(u32, Vec3)> = self.cod.records()
            .filter(|f| f.health > 0 && f.species != FishSpecies::Pufferfish)
            .map(|f| (f.id, f.pos))
            .collect();
        for mob in &mut self.mobs {
            if mob.kind != MobKind::Fox { continue; }
            mob.fox_fish = fish.iter()
                .map(|&(id, pos)| (id, pos, (pos - mob.pos).length()))
                .filter(|&(_, _, d)| d <= crate::raposa::HUNT_RANGE)
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .map(|(id, pos, _)| (id, pos));
        }
    }

    /// Publica p/ cada urso polar adulto o salmão mais perto
    /// (só salmão é presa dele, como no clássico).
    pub(super) fn publish_bear_fish(&mut self) {
        if !self.mobs.iter().any(|m| m.kind == MobKind::PolarBear
            && !m.is_juvenile() && m.health > 0.0) {
            return;
        }
        let fish: Vec<(u32, Vec3)> = self.cod.records()
            .filter(|f| f.health > 0 && f.species == FishSpecies::Salmon)
            .map(|f| (f.id, f.pos))
            .collect();
        for mob in &mut self.mobs {
            if mob.kind != MobKind::PolarBear { continue; }
            mob.bear_fish = fish.iter()
                .map(|&(id, pos)| (id, pos, (pos - mob.pos).length()))
                .filter(|&(_, _, d)| d <= crate::urso::HUNT_RANGE)
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .map(|(id, pos, _)| (id, pos));
        }
    }

    /// Mordidas de raposa/urso em peixe: aplica na frota e o
    /// loot cai no chão (a raposa pega se valer mais que o da
    /// boca).
    pub(super) fn apply_fox_fish_bites(&mut self, bites: &[(u32, u8)]) {
        for &(id, damage) in bites {
            if let Some(dead) = self.cod.hurt(id, damage) {
                self.drops.push(DroppedItem::new(
                    ItemStack::new(&self.items, dead.species.loot(), 1),
                    dead.pos, Vec3::ZERO));
            }
        }
    }

    pub(super) fn update_cod(&mut self,dt:f32) {
        for dead in self.cod.tick(&self.world,self.player.pos,dt) {
            self.drop_cod(dead);
        }
        let player=(self.survival.mode==GameMode::Survival&&!self.survival.is_dead()).then(||self.player.aabb());
        let hits=self.cod.puff_tick(&self.world,self.player.pos,dt,player,&self.mobs,self.settings.difficulty);
        for hit in hits{
            use crate::alchemy::EffectKind;
            if let Some(id)=hit.target{
                if let Some(m)=self.mobs.iter_mut().find(|m|m.id==id&&m.health>0.){
                    // No player-credit or fake retaliation: existing mob
                    // death pass handles the unowned contact damage.
                    m.health-=hit.damage*m.effects.resistance_factor();
                    m.hurt_timer=0.35;
                    if m.health>0.&&crate::pufferfish::mob_poisonable(m.kind){m.effects.apply_java_periodic(EffectKind::Poison,0,hit.poison_ticks);}
                }
            }else if !self.try_shield_block(hit.source-self.player.pos,hit.damage){
                let (applied,_)=self.survival.damage_reduced(hit.damage,&self.items);
                if applied>0.{self.survival.add_exhaustion(0.1);
                    if !self.survival.is_dead(){self.survival.effects.apply_java_periodic(EffectKind::Poison,0,hit.poison_ticks);}
                }
            }
        }
    }

    pub(super) fn cod_vertices(&self,out:&mut Vec<GpuVertex>,time:f32) {
        let tile=crate::texture::TILE_WOOL;
        for (fish,wet) in self.cod.render_records() {
            let d=fish.pos-self.player.pos;
            if fish.health==0 || d.dot(d)>1600.0 || !self.world.is_resident(fish.pos.block_pos()) {continue;}
            let light=self.light_at(fish.pos+Vec3::new(0.0,0.14,0.0));
            if let Some(variant)=fish.tropical{
                let (parts,n)=crate::mob_model::tropical_parts(variant.body()==1,time*20.,wet);
                let start=out.len();
                let base=variant.base().rgb();let paint=variant.paint().rgb();
                self.boss_vertices(out,&parts[..n],fish.pos,fish.yaw,base,light);
                let end=out.len();
                // Duplicate only tropical-fish vertices. Overlay samples
                // the same UVs, cutout alpha and local pattern sheet.
                out.extend_from_within(start..end);
                let layer=crate::texture::TILE_TROPICAL_PATTERN_FIRST as u32+u32::from(variant.body())*6+u32::from(variant.pattern());
                for v in &mut out[end..]{
                    v.tile=layer;
                    for i in 0..3{v.color[i]*=paint[i]/base[i];v.position[i]+=v.normal[i]*0.0005;}
                }
                continue;
            }
            if fish.species==FishSpecies::Pufferfish{
                let (parts,n)=crate::mob_model::puffer_parts(fish.puff,time*20.);
                self.boss_vertices(out,&parts[..n],fish.pos,fish.yaw,[1.;3],light);
                continue;
            }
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
    let cod=CodRecord{species:FishSpecies::Cod,puff:crate::pufferfish::PuffState::Small,tropical:None,id:1,pos:Vec3::new(6.5,160.3,5.5),yaw:0.,health:2,name:ItemName::new("Nemo")};
    let salmon=CodRecord{species:FishSpecies::Salmon,puff:crate::pufferfish::PuffState::Small,tropical:None,id:2,pos:Vec3::new(10.5,160.3,5.5),yaw:0.,health:1,name:ItemName::new("Rio")};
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

#[cfg(test)]
#[test]
fn puffer_bucket_real_app_puff_sting_and_reopens(){
    use crate::{advancement::{Advancement,Catalog,split_qa_save},advancement_qa,save::PlayerSave,vanilla_data::TagBake,
        cod::{CodRecord,BucketFishHealth},pufferfish::PuffState,item::{ITEM_PUFFERFISH_BUCKET,ITEM_WATER_BUCKET,ItemName},alchemy::EffectKind};
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-puffer-{}-{nonce}",std::process::id()));
    std::fs::create_dir(&root).unwrap();
    struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(root.clone());let seed=55;
    let mut world=World::new(seed);
    for x in 3..=13{for z in 3..=13{for y in 159..164{
        world.set_block_quiet(IVec3::new(x,y,z),if y==159{crate::block::STONE}else if y==160&&(5..=11).contains(&x)&&(4..=7).contains(&z){crate::block::WATER}else{crate::block::AIR});
    }}}
    let puffer=CodRecord{species:FishSpecies::Pufferfish,puff:PuffState::Full,tropical:None,id:1,pos:Vec3::new(8.5,160.3,5.5),yaw:0.,health:2,name:ItemName::new("Bola")};
    assert!(world.set_cod_records(&[puffer]));
    let feet=Vec3::new(8.5,160.,8.5);
    let mut survival=SurvivalState::new();survival.mode=GameMode::Creative;
    let items=ItemRegistry::new();let water=ItemStack::new(&items,ITEM_WATER_BUCKET,1);survival.inventory.slots[0]=Some(water);
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA baiacu",seed,GameMode::Creative.name()).unwrap();
    save::save_game(&world,&PlayerSave::new(feet,0.,0.,feet,survival),&Default::default(),&entry.save_path).unwrap();
    advancement_qa::sign_new(&root,&entry.save_path).unwrap();
    let catalog=||{
        let tags=TagBake::default();
        Catalog::new(vec![Advancement::from_local("husbandry/qa_puffer",
            br#"{"criteria":{"a":{"trigger":"minecraft:filled_bucket","conditions":{"item":{"items":"minecraft:pufferfish_bucket"}}}},"rewards":{"experience":2}}"#,&tags,|_|None).unwrap()]).unwrap()
    };
    let mut app=App::build(AudioEngine::silent_for_test);
    app.advancement_scope=Some(root.clone());app.current_world=Some(entry.clone());app.load_save_from(&entry.save_path).unwrap();
    app.advancement_fixture=Some(catalog());app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.settings.difficulty=crate::shell::Difficulty::Normal;
    let aim=|app:&mut App,target:Vec3|{
        app.player=Player::new(Vec3::new(target.x,160.,8.5));let d=target+Vec3::new(0.,0.15,0.)-app.player.eye();
        app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    aim(&mut app,puffer.pos);assert!(app.use_bucket(None));assert_eq!(app.survival.inventory.held(),Some(water));
    assert_eq!(app.survival.experience.total,2);assert!(app.cod.records().next().is_none());
    let bucket=app.survival.inventory.slots.iter().flatten().find(|s|s.item==ITEM_PUFFERFISH_BUCKET).copied().unwrap();
    assert_eq!(bucket.name,puffer.name);assert_eq!(bucket.fish_bucket_health,BucketFishHealth::new(2));
    assert!(app.save_game());let (base,progress)=split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap();
    assert_eq!(save::save_version_of(&base),Some(save::SAVE_VERSION_PUFFERFISH));assert_eq!(progress.obtained.len(),1);
    app.load_save_from(&entry.save_path).unwrap();app.eco=None;app.advancement_fixture=Some(catalog());
    app.survival.inventory.selected=app.survival.inventory.slots.iter().position(|s|*s==Some(bucket)).unwrap();
    aim(&mut app,puffer.pos);assert!(app.use_bucket(None));assert_eq!(app.survival.inventory.held(),Some(bucket));
    let r=*app.cod.records().next().unwrap();assert_eq!(r.puff,PuffState::Small);assert_eq!(r.name,puffer.name);assert_eq!(r.health,2);
    // Isolated one-cell water basin; threat ignores LOS, contact is
    // outside the expanded player box until the deliberate approach.
    let c=r.pos.block_pos();
    for p in [IVec3::new(1,0,0),IVec3::new(-1,0,0),IVec3::new(0,0,1),IVec3::new(0,0,-1)]{
        for y in 0..=1{app.world.set_block_quiet(c+p+IVec3::new(0,y,0),crate::block::STONE);}
    }
    app.survival.mode=GameMode::Survival;app.player=Player::new(Vec3::new(r.pos.x+1.9,r.pos.y-0.3,r.pos.z));
    for _ in 0..41{app.update_cod(0.05);}
    let full=*app.cod.records().next().unwrap();
    assert_eq!(full.puff,PuffState::Full);assert_eq!(app.survival.health,20.);
    app.player=Player::new(full.pos+Vec3::new(0.9,-0.3,0.));app.update_cod(0.05);
    assert_eq!(app.survival.health,17.);assert_eq!(app.survival.effects.get(EffectKind::Poison).unwrap().remaining,6.);
    assert!(app.save_game());app.load_save_from(&entry.save_path).unwrap();app.eco=None;
    let live=app.cod.records().next().unwrap();assert_eq!(live.puff,PuffState::Full);assert_eq!(live.name,puffer.name);assert_eq!(live.health,2);
    assert_eq!(app.survival.experience.total,2);assert_eq!(app.survival.effects.get(EffectKind::Poison).unwrap().remaining,6.);
    let mut art=Vec::new();app.cod_vertices(&mut art,0.3);assert_eq!(art.len(),13*36);
    assert!(art.iter().all(|v|v.tile==crate::texture::TILE_PUFFERFISH_SHEET as u32));
    println!("PUFFER_REAL_APP_OK capture=1 release_small=1 full41=1 damage=3 poison=120 xp=2 reopens=2 model=13");
}

#[cfg(test)]
#[test]
fn tropical_real_app_two_patterns_and_reopens(){
    use crate::{advancement::{Advancement,Catalog,split_qa_save},advancement_qa,save::PlayerSave,vanilla_data::TagBake,
        cod::{CodRecord,BucketFishHealth},pufferfish::PuffState,tropical_fish::TropicalVariant,dye_palette::DyeColor as C,
        item::{ITEM_TROPICAL_FISH_BUCKET,ITEM_WATER_BUCKET,ItemName}};
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-tropical-{}-{nonce}",std::process::id()));
    std::fs::create_dir(&root).unwrap();struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(root.clone());let seed=57;
    let mut world=World::new(seed);
    for x in 3..=13{for z in 3..=13{for y in 159..164{
        world.set_block_quiet(IVec3::new(x,y,z),if y==159{crate::block::STONE}else if y==160&&(5..=11).contains(&x)&&(4..=7).contains(&z){crate::block::WATER}else{crate::block::AIR});
    }}}
    let small=TropicalVariant::new(0,4,C::Pink,C::Cyan).unwrap();
    let large=TropicalVariant::new(1,5,C::Orange,C::Blue).unwrap();
    let make=|id,x,variant,name|CodRecord{species:FishSpecies::Tropical,puff:PuffState::Small,tropical:Some(variant),id,pos:Vec3::new(x,160.3,5.5),yaw:0.,health:2,name:ItemName::new(name)};
    let a=make(1,6.5,small,"Rosa");let b=make(2,10.5,large,"Azul");assert!(world.set_cod_records(&[a,b]));
    let feet=Vec3::new(8.5,160.,8.5);
    let mut survival=SurvivalState::new();survival.mode=GameMode::Creative;
    let items=ItemRegistry::new();let water=ItemStack::new(&items,ITEM_WATER_BUCKET,1);survival.inventory.slots[0]=Some(water);
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA tropical",seed,GameMode::Creative.name()).unwrap();
    save::save_game(&world,&PlayerSave::new(feet,0.,0.,feet,survival),&Default::default(),&entry.save_path).unwrap();
    advancement_qa::sign_new(&root,&entry.save_path).unwrap();
    let catalog=||{
        let tags=TagBake::default();
        Catalog::new(vec![Advancement::from_local("husbandry/qa_tropical",
            br#"{"criteria":{"a":{"trigger":"minecraft:filled_bucket","conditions":{"item":{"items":"minecraft:tropical_fish_bucket"}}}},"rewards":{"experience":2}}"#,&tags,|_|None).unwrap()]).unwrap()
    };
    let mut app=App::build(AudioEngine::silent_for_test);
    app.advancement_scope=Some(root.clone());app.current_world=Some(entry.clone());app.load_save_from(&entry.save_path).unwrap();
    app.advancement_fixture=Some(catalog());app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;
    let aim=|app:&mut App,target:Vec3|{
        app.player=Player::new(Vec3::new(target.x,160.,8.5));let d=target+Vec3::new(0.,0.15,0.)-app.player.eye();
        app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    for r in [a,b]{aim(&mut app,r.pos);assert!(app.use_bucket(None));assert_eq!(app.survival.inventory.held(),Some(water));}
    assert_eq!(app.survival.experience.total,2);assert_eq!(app.cod.records().count(),0);
    let buckets:Vec<_>=app.survival.inventory.slots.iter().flatten().filter(|s|s.item==ITEM_TROPICAL_FISH_BUCKET).copied().collect();
    assert_eq!(buckets.len(),2);
    for r in [a,b]{assert!(buckets.iter().any(|s|s.name==r.name&&s.fish_bucket_health==BucketFishHealth::tropical(r.health,r.tropical.unwrap())));}
    assert!(app.save_game());let (base,progress)=split_qa_save(&std::fs::read(&entry.save_path).unwrap()).unwrap();
    assert_eq!(save::save_version_of(&base),Some(save::SAVE_VERSION_TROPICAL_FISH));assert_eq!(progress.obtained.len(),1);
    app.load_save_from(&entry.save_path).unwrap();app.eco=None;app.advancement_fixture=Some(catalog());
    for r in [a,b]{
        app.survival.inventory.selected=app.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.name==r.name&&s.item==ITEM_TROPICAL_FISH_BUCKET)).unwrap();
        aim(&mut app,r.pos);assert!(app.use_bucket(None));
    }
    assert_eq!(app.cod.records().count(),2);
    for r in [a,b]{assert!(app.cod.records().any(|x|x.name==r.name&&x.tropical==r.tropical&&x.health==r.health));}
    assert!(app.save_game());app.load_save_from(&entry.save_path).unwrap();app.eco=None;
    let mut art=Vec::new();app.cod_vertices(&mut art,0.3);
    assert_eq!(art.len(),(5+6)*36*2);
    for (v,n) in [(small,5usize),(large,6usize)]{
        let base=if v.body()==0{crate::texture::TILE_TROPICAL_A}else{crate::texture::TILE_TROPICAL_B}as u32;
        let pattern=crate::texture::TILE_TROPICAL_PATTERN_FIRST as u32+u32::from(v.body())*6+u32::from(v.pattern());
        assert_eq!(art.iter().filter(|x|x.tile==base).count(),n*36);
        assert_eq!(art.iter().filter(|x|x.tile==pattern).count(),n*36);
    }
    println!("TROPICAL_REAL_APP_OK capture=2 release=2 patterns=2 health=2 names=2 reopens=2 xp=2 parts=5_6");
}

#[cfg(test)]
#[test]
#[ignore="requires disposable scene prepared by dot_qa_peixes_exoticos"]
fn exotic_fish_prepared_scene_capture_release_reopen(){
    use crate::{cod::{BucketFishHealth,FishSpecies},item::{ITEM_PUFFERFISH_BUCKET,ITEM_TROPICAL_FISH_BUCKET,ITEM_WATER_BUCKET},pufferfish::PuffState};
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_EXOTIC_FISH_ROOT").unwrap());
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.slug=="qa-baiacu-e-peixes-tropicais").unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;
    app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    let records:Vec<_>=app.cod.records().copied().collect();assert_eq!(records.len(),3);
    for (slot,fish) in records.iter().enumerate(){
        app.survival.inventory.selected=slot;assert_eq!(app.held_stack().unwrap().item,ITEM_WATER_BUCKET);
        app.player.pos=Vec3::new(fish.pos.x,161.,8.5);let d=fish.pos+Vec3::new(0.,0.12,0.)-app.player.eye();
        app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));assert!(app.capture_cod());
        let s=app.held_stack().unwrap();assert_eq!(s.name,fish.name);
        let (item,h)=if fish.species==FishSpecies::Pufferfish{
            (ITEM_PUFFERFISH_BUCKET,BucketFishHealth::new(fish.health))
        }else{(ITEM_TROPICAL_FISH_BUCKET,BucketFishHealth::tropical(fish.health,fish.tropical.unwrap()))};
        assert_eq!((s.item,s.fish_bucket_health),(item,h));
    }
    assert_eq!(app.cod.records().count(),0);assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);assert!(app.save_game());
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());
    for (slot,fish) in records.iter().enumerate(){
        app.survival.inventory.selected=slot;app.player.pos=Vec3::new(fish.pos.x,161.,8.5);
        let d=Vec3::new(fish.pos.x,160.5,5.5)-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
        assert!(app.release_cod(None));assert_eq!(app.held_stack().unwrap().item,crate::item::ITEM_BUCKET);
    }
    assert!(app.save_game());app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    let got:Vec<_>=app.cod.records().collect();assert_eq!(got.len(),3);
    for fish in records{let actual=got.iter().find(|r|r.name==fish.name).unwrap();
        assert_eq!((actual.species,actual.health,actual.tropical),(fish.species,fish.health,fish.tropical));
        assert_eq!(actual.puff,PuffState::Small);}
    println!("GENERAL_EXOTIC_FISH_APP_OK captures=3 releases=3 names=3 health=3 patterns=2 puffer_reset=1 reopens=2 source_before_save_unchanged=1");
}

#[cfg(test)]
#[test]
fn school_real_app_reacquires_after_reopen_and_capture_detaches(){
    use crate::{cod::CodRecord,pufferfish::PuffState,item::{ITEM_WATER_BUCKET,ITEM_SALMON_BUCKET,ItemName},save::PlayerSave};
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-school-{}-{nonce}",std::process::id()));
    std::fs::create_dir(&root).unwrap();struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(root.clone());let seed=62;
    let mut world=World::new(seed);
    for x in 3..=13{for z in 3..=13{for y in 159..165{
        world.set_block_quiet(IVec3::new(x,y,z),if y==159{crate::block::STONE}else if (160..=162).contains(&y)&&(5..=11).contains(&x)&&(5..=11).contains(&z){crate::block::WATER}else{crate::block::AIR});
    }}}
    let records:[CodRecord;3]=std::array::from_fn(|i|CodRecord{species:FishSpecies::Salmon,puff:PuffState::Small,tropical:None,id:i as u32+1,
        pos:Vec3::new(6.5+i as f32*2.,160.3,8.5),yaw:0.,health:2,name:ItemName::new(["Um","Dois","Tres"][i])});
    assert!(world.set_cod_records(&records));
    let feet=Vec3::new(8.5,160.,12.5);
    let mut survival=SurvivalState::new();survival.mode=GameMode::Creative;
    let items=ItemRegistry::new();let water=ItemStack::new(&items,ITEM_WATER_BUCKET,1);survival.inventory.slots[0]=Some(water);
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA cardume",seed,GameMode::Creative.name()).unwrap();
    save::save_game(&world,&PlayerSave::new(feet,0.,0.,feet,survival),&Default::default(),&entry.save_path).unwrap();
    crate::advancement_qa::sign_new(&root,&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.advancement_scope=Some(root.clone());app.current_world=Some(entry.clone());
    app.load_save_from(&entry.save_path).unwrap();app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;
    assert!(app.cod.school_metrics_qa().is_none());
    app.cod.set_schooling_qa(true);
    let mut max_step=0f32;
    let gather=|app:&mut App,max_step:&mut f32|->(u32,u32,usize){
        let mut previous:[Vec3;3]=std::array::from_fn(|i|app.cod.records().find(|r|r.id==i as u32+1).unwrap().pos);
        for t in 1..=240{
            app.update_cod(0.1);
            for i in 0..3{let p=app.cod.records().find(|r|r.id==i as u32+1).unwrap().pos;
                *max_step=(*max_step).max((p-previous[i]).length());previous[i]=p;}
            if let Some((follower,leader))=(1..=3).find_map(|id|app.cod.school_leader_qa(id).map(|leader|(id,leader))){
                assert!(app.cod.school_size_qa(leader).unwrap()>=2);
                assert_eq!(app.cod.records().find(|r|r.id==follower).unwrap().species,FishSpecies::Salmon);
                return (follower,leader,t);
            }
        }
        panic!("cardume não adquiriu em 240 passos");
    };
    let (_,_,first)=gather(&mut app,&mut max_step);
    assert!(app.save_game());app.load_save_from(&entry.save_path).unwrap();app.eco=None;app.cod.set_schooling_qa(true);
    for id in 1..=3{assert_eq!(app.cod.school_leader_qa(id),None);assert_eq!(app.cod.school_size_qa(id),Some(1));}
    let (_,leader,second)=gather(&mut app,&mut max_step);
    let record=*app.cod.records().find(|r|r.id==leader).unwrap();
    let followers:Vec<_>=(1..=3).filter(|&id|app.cod.school_leader_qa(id)==Some(leader)).collect();assert!(!followers.is_empty());
    // Real player ray and bucket. Try clear directions without moving the
    // fish or forging the hit result.
    let mut aimed=false;
    for angle in 0..16{
        let a=angle as f32*std::f32::consts::TAU/16.;
        let target=record.pos+Vec3::new(0.,0.15,0.);
        let eye=target+Vec3::new(a.cos()*2.1,0.,a.sin()*2.1);
        app.player=Player::new(eye-Vec3::new(0.,1.62,0.));
        let d=target-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
        if app.cod.target(&app.world,app.player.eye(),app.player.look_dir(),4.5)==Some(leader){aimed=true;break;}
    }
    assert!(aimed,"líder visível para balde");
    assert!(app.use_bucket(None));assert_eq!(app.survival.inventory.held(),Some(water));
    assert!(!app.cod.records().any(|r|r.id==leader));
    for id in followers{assert_eq!(app.cod.school_leader_qa(id),None);}
    let bucket=app.survival.inventory.slots.iter().flatten().find(|s|s.item==ITEM_SALMON_BUCKET).unwrap();
    assert_eq!(bucket.name,record.name);assert_eq!(bucket.fish_bucket_health.unwrap().get(),record.health);
    assert!(app.save_game());app.load_save_from(&entry.save_path).unwrap();app.eco=None;
    assert_eq!(app.cod.records().filter(|r|r.species==FishSpecies::Salmon).count(),2);
    assert!(app.survival.inventory.slots.iter().flatten().any(|s|s.item==ITEM_SALMON_BUCKET&&s.name==record.name));
    assert!(max_step<=0.094);
    println!("SCHOOL_REAL_APP_OK acquired=2 capture=1 persisted=2 reopens=2 transient=1 max_step={max_step:.6} first={first} second={second}");
}

#[cfg(test)]
#[test]
#[ignore="requires disposable scene prepared by dot_qa_cardume"]
fn general23_school_prepared_scene_signed_scope_and_reload(){
    use crate::cod::{SCHOOL_QA_SLUG,SCHOOL_QA_ROOT_MARKER,SCHOOL_QA_WORLD_MARKER};
    let source_root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_SCHOOL_ROOT").unwrap());
    let source=crate::shell::list_worlds(&source_root.join("mundos")).into_iter().find(|e|e.slug==SCHOOL_QA_SLUG).unwrap();
    let original=std::fs::read(&source.save_path).unwrap();
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-school-signed-{}-{nonce}",std::process::id()));
    std::fs::create_dir(&root).unwrap();
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Guard(root.clone());
    let dir=root.join("mundos").join(SCHOOL_QA_SLUG);std::fs::create_dir_all(&dir).unwrap();
    let path=dir.join(crate::shell::WORLD_SAVE_FILE);std::fs::write(&path,&original).unwrap();
    let entry=WorldEntry{dir:dir.clone(),save_path:path.clone(),..source.clone()};
    std::fs::copy(source_root.join(SCHOOL_QA_ROOT_MARKER),root.join(SCHOOL_QA_ROOT_MARKER)).unwrap();
    std::fs::copy(source.dir.join(SCHOOL_QA_WORLD_MARKER),dir.join(SCHOOL_QA_WORLD_MARKER)).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    // A regular open is intentionally unchanged despite the scene name.
    app.load_save_in_preview_scope(&path,None).unwrap();assert!(app.cod.school_metrics_qa().is_none());
    app.load_save_in_preview_scope(&path,Some(&root)).unwrap();app.current_world=Some(entry.clone());app.eco=None;
    app.screen=ShellScreen::Playing;app.grabbed=true;
    assert!(app.cod.school_metrics_qa().is_some());assert_eq!(app.cod.records().count(),10);
    let gather=|app:&mut App| {
        for t in 1..=320{
            app.update_cod(0.1);
            assert_eq!(app.cod.school_leader_qa(10),None);
            let schools:std::collections::HashSet<_>=app.cod.records().filter(|f|app.cod.school_leader_qa(f.id).is_some()).map(|f|f.species as u8).collect();
            if schools.len()==3{return t;}
        }
        panic!("As três espécies não formaram cardume no orçamento QA");
    };
    let t1=gather(&mut app);
    assert!(app.save_game(),"{}",app.error_message);
    app.load_save_in_preview_scope(&path,Some(&root)).unwrap();app.current_world=Some(entry);app.eco=None;
    assert!(app.cod.school_metrics_qa().is_some());
    assert!(app.cod.records().all(|f|app.cod.school_leader_qa(f.id).is_none()));
    let t2=gather(&mut app);
    app.load_save_in_preview_scope(&path,None).unwrap();assert!(app.cod.school_metrics_qa().is_none());
    // Tampering with either marker must fail closed rather than silently
    // enabling the experiment on an otherwise valid ordinary save.
    std::fs::write(dir.join(SCHOOL_QA_WORLD_MARKER),b"invalid").unwrap();
    app.load_save_in_preview_scope(&path,Some(&root)).unwrap();assert!(app.cod.school_metrics_qa().is_none());
    assert_eq!(std::fs::read(&source.save_path).unwrap(),original);
    println!("GENERAL_SCHOOL_SCENE_OK schools=3 puffer_excluded=1 reopened=1 reacquired=1 ordinary_off=1 invalid_off=1 source_unchanged=1 t1={t1} t2={t2}");
}
