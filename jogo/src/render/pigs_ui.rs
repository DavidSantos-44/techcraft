//! Montaria selável: porco (vara de cenoura), camelo (WASD +
//! dash no espaço) e strider (vara de fungo distorcido, sobre
//! a lava). O camelo leva um pequeno animal ligado
//! por corda atrás do condutor. Desmonta com
//! Control, como nas demais montarias.
use super::*;
use crate::item::{ITEM_CARROT_ON_A_STICK,ITEM_SADDLE};

impl App {
    fn pig_seat(mob:&Mob)->Vec3{
        if mob.kind==MobKind::Camel{return Self::camel_seat(mob,false)}
        mob.pos+Vec3::new(0.,mob.def().height,0.)
    }
    fn camel_seat(m:&Mob,rear:bool)->Vec3{
        let back=if rear{0.58}else{0.02};
        let h=if rear{1.87}else{1.955};
        m.pos+Vec3::new(m.yaw.sin()*back,h-0.70*m.camel_fold,m.yaw.cos()*back)
    }
    pub(super) fn sync_camel_guest(&mut self){
        let Some(id)=self.camel_guest else{return};
        let Some(m)=self.mobs.iter().find(|m|Some(m.id)==self.pig_mount&&m.kind==MobKind::Camel) else{self.camel_guest=None;return};
        let seat=Self::camel_seat(m,true);
        if let Some(g)=self.mobs.iter_mut().find(|g|g.id==id&&g.health>0.){
            g.pos=seat;g.vel=Vec3::ZERO;
        }else{self.camel_guest=None;}
    }
    fn guest_exit(&self,player:Vec3)->Option<Vec3>{
        let m=self.mobs.iter().find(|m|Some(m.id)==self.pig_mount)?;
        let seat=Self::camel_seat(m,true);
        let h=m.pos.y-seat.y;
        for d in [(1.2,0.),(-1.2,0.),(0.,1.2),(0.,-1.2)]{
            if let Some(p)=crate::vehicle::dismount_toward(&self.world,seat,&[h,h+0.5,h+1.],[d],|_|false){
                if (player-p).length()>0.85&&(p-m.pos).length()>0.9{return Some(p)}
            }
        }
        None
    }
    pub(super) fn try_use_pig(&mut self,index:usize)->bool{
        if self.eco.is_some()||self.player.seated||self.pig_mount.is_some()
            ||!matches!(self.mobs[index].kind,MobKind::Pig|MobKind::Camel|MobKind::Strider){return false;}
        let mob=&self.mobs[index];
        #[cfg(feature="visual-camelo-astra")]
        if self.duna_world()&&(8300..8306).contains(&mob.id){return true;}
        if mob.is_juvenile()||mob.health<=0.||mob.eco_id.is_some(){return false;}
        let held=self.held_stack();
        if held.is_some_and(|s|crate::breeding::accepts_food(mob.kind,s.item)){return false;}
        if held.is_some_and(|s| s.item==ITEM_SADDLE){
            if !mob.mount_saddled()&&self.mobs.iter().filter(|m|m.farm_kept).count()>=crate::farm_save::CAP&&!mob.farm_kept{return true;}
            if self.mobs[index].saddle_pig()&&self.survival.mode==GameMode::Survival{
                self.survival.inventory.consume_from(self.survival.inventory.selected,1);
                self.farm_active=true;
            }
            return true;
        }
        if !mob.mount_saddled(){return false;}
        let seat=Self::pig_seat(mob);
        if !crate::vehicle::can_board(&self.world,seat,self.player.pos,4.){return true;}
        if mob.kind==MobKind::Camel{
            let mut standing=*mob;
            standing.camel_fold=0.;
            if !crate::vehicle::can_board(&self.world,Self::pig_seat(&standing),self.player.pos,4.){return true}
            let rear=Self::camel_seat(&standing,true);
            self.camel_guest=self.mobs.iter().find(|g|
                matches!(g.kind,MobKind::Chicken|MobKind::Rabbit)&&g.health>0.&&
                matches!(g.leash,Some(crate::vela_corda::LeashAnchor::Player))&&
                crate::vehicle::can_board(&self.world,rear,g.pos,4.)).map(|g|g.id);
        }
        self.pig_mount=Some(mob.id);
        self.sync_camel_guest();
        self.apply_vehicle_seat(seat);
        true
    }
    pub(super) fn detach_pig(&mut self){
        if let Some(id)=self.camel_guest.take(){
            if let Some(p)=self.guest_exit(self.player.pos){
                if let Some(g)=self.mobs.iter_mut().find(|m|m.id==id){g.pos=p;}
            }
        }
        if let Some(id)=self.pig_mount.take(){
            if let Some(m)=self.mobs.iter_mut().find(|m|m.id==id){m.pig_controlled=false;}
            self.player.seated=false;
        }
    }
    pub(super) fn clear_missing_pig(&mut self){
        if self.pig_mount.is_some_and(|id|!self.mobs.iter().any(|m|m.id==id&&m.mount_saddled()&&m.health>0.)){
            self.detach_pig();
        }
    }
    pub(super) fn update_pig(&mut self,dt:f32)->bool{
        self.clear_missing_pig();
        let Some(id)=self.pig_mount else{return false;};
        let i=self.mobs.iter().position(|m|m.id==id).unwrap();
        let seat=Self::pig_seat(&self.mobs[i]);
        let steer=self.grabbed&&!self.ui_open;
        if steer&&sneak_pressed(self.mod_keys()){
            let h=seat.y-self.mobs[i].pos.y;
            if let Some(p)=crate::vehicle::dismount(&self.world,seat,&[-h,0.5-h,1.-h],|_|false){
                if self.camel_guest.is_some()&&self.guest_exit(p).is_none(){return true}
                self.player.pos=p;self.detach_pig();self.player.vel=Vec3::ZERO;self.fall_peak_y=p.y;
                return true;
            }
        }
        if self.mobs[i].kind==MobKind::Camel{
            // WASD relativo à câmera; espaço = dash com recarga.
            let axis=|a:KeyCode,b:KeyCode|if steer{
                i8::from(self.keys.contains(&a))as f32-i8::from(self.keys.contains(&b))as f32
            }else{0.};
            let forward=axis(KeyCode::KeyW,KeyCode::KeyS);
            let side=axis(KeyCode::KeyD,KeyCode::KeyA);
            let dash=steer&&self.keys.contains(&KeyCode::Space);
            let before=self.mobs[i];
            self.mobs[i].steer_camel(&self.world,self.player.yaw,forward,side,dash,dt);
            if [false,true].into_iter().any(|rear|(!rear||self.camel_guest.is_some())&&crate::vehicle::blocked(&self.world,crate::vehicle::player_box(Self::camel_seat(&self.mobs[i],rear)),true)){
                self.mobs[i]=before;
            }
            self.sync_camel_guest();
        }else if self.mobs[i].kind==MobKind::Strider{
            let rod=self.held_stack().is_some_and(|s|
                s.item==crate::fauna_infernal::ITEM_VARA_FUNGO_DISTORCIDO);
            self.mobs[i].steer_strider(&self.world,self.player.yaw,steer&&rod,dt);
        }else{
            let rod=self.held_stack().is_some_and(|s|s.item==ITEM_CARROT_ON_A_STICK);
            // Control direction by the camera, not keyboard. Without the rod,
            // no directional input affects the pig.
            self.mobs[i].steer_pig(&self.world,self.player.yaw,steer&&rod,dt);
        }
        let seat=Self::pig_seat(&self.mobs[i]);self.apply_vehicle_seat(seat);
        true
    }
    pub(super) fn restore_pig_saddles(mobs:&mut [Mob],ids:&[u64]){
        for m in mobs{m.restore_pig_saddle(ids.binary_search(&m.id).is_ok());}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pig_saddle_mount_steer_wall_dismount_save_drop(){
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(101);
        for x in 2..=14{for z in 2..=14{
            app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);
        }}
        for y in 150..=153{for z in 3..=13{app.world.set_block_quiet(IVec3::new(12,y,z),STONE);}}
        let p=Vec3::new(8.5,150.,8.5);
        app.mobs=vec![Mob::new(MobKind::Pig,p,501)];
        let aim=|app:&mut App,pos:Vec3|{
            let d=pos-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
        };
        app.player=Player::new(p+Vec3::new(0.,0.,2.5));aim(&mut app,p+Vec3::new(0.,0.4,0.));
        app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.ui_open=false;
        app.survival.mode=GameMode::Survival;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_SADDLE,1));
        app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_SADDLE,1));
        app.survival.inventory.slots[3]=Some(ItemStack::new(&app.items,ITEM_CARROT_ON_A_STICK,1));
        app.survival.inventory.slots[4]=Some(ItemStack::new(&app.items,crate::item::ITEM_DIAMOND_SWORD,1));
        let before=app.mobs[0];let mut bare=Vec::new();app.mob_vertices(&mut bare,&before);
        app.survival.inventory.selected=0;app.use_right(true);
        assert!(app.mobs[0].pig_saddled());assert!(app.held_stack().is_none());
        let mut saddle_art=Vec::new();app.mob_vertices(&mut saddle_art,&app.mobs[0]);
        assert_eq!(saddle_art.iter().filter(|v|v.tile==crate::texture::TILE_PIG_SADDLE as u32).count(),bare.len());
        app.survival.inventory.selected=1;app.use_right(true);
        assert_eq!(app.held_stack().unwrap().count,1);
        app.survival.inventory.selected=2;app.use_right(true);
        assert_eq!(app.pig_mount,Some(501));assert!(app.player.seated);
        app.player.yaw=-std::f32::consts::FRAC_PI_2;
        app.keys.insert(KeyCode::KeyW);
        for _ in 0..20{app.update(0.05);}
        assert!((app.mobs[0].pos.x-p.x).abs()<0.01);
        app.survival.inventory.selected=3;
        for _ in 0..90{app.update(0.05);}
        assert!(app.mobs[0].pos.x>p.x+1.0&&app.mobs[0].pos.x<12.);
        assert!(app.player.seated);assert_eq!(app.mobs[0].id,501);
        let stopped=app.mobs[0].pos.x;
        for _ in 0..15{app.update(0.05);}
        assert!((app.mobs[0].pos.x-stopped).abs()<0.01);
        app.keys.clear();app.keys.insert(KeyCode::ControlLeft);
        assert!(app.update_pig(0.05));assert!(!app.player.seated&&app.pig_mount.is_none());
        app.keys.clear();
        let dir=std::env::temp_dir().join(format!("techcraft-pig-ride-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
        app.current_world=Some(crate::shell::WorldEntry{name:"QA porco".into(),slug:"qa-porco".into(),dir:dir.clone(),
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        assert!(app.save_game());let disk=save::load_game(&path).unwrap();
        assert_eq!(disk.versao,73);assert_eq!(disk.world.pig_saddle_ids(),&[501]);
        app.load_save_from(&path).unwrap();app.eco=None;
        let i=app.mobs.iter().position(|m|m.id==501).unwrap();
        assert!(app.mobs[i].pig_saddled());assert!(!app.player.seated&&app.pig_mount.is_none());
        let p=app.mobs[i].pos;app.player=Player::new(p+Vec3::new(-2.,0.,0.));aim(&mut app,p+Vec3::new(0.,0.4,0.));
        app.survival.inventory.selected=4;app.attack_cooldown=0.;app.mobs[i].health=1.;
        assert!(app.attack_tick());
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_SADDLE).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
        assert!(app.save_game());app.load_save_from(&path).unwrap();
        assert!(app.world.pig_saddle_ids().is_empty());
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_SADDLE).count(),1);
        std::fs::remove_dir_all(dir).unwrap();
        println!("PIG_RIDE_APP_OK saddle=1 repeat=1 no_rod=1 steering=1 wall=1 dismount=1 death_drop=1 reopens=2");
    }
    #[test]
    fn pig_local_art_routes_without_bundled_resources(){
        let tmp=std::env::temp_dir().join(format!("techcraft-pig-local-art-{}",std::process::id()));
        let bytes=[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,16,141,40,253,15,0,3,74,1,226,84,156,61,133,0,0,0,0,73,69,78,68,174,66,96,130];
        for path in ["entity/pig/pig_saddle","item/carrot_on_a_stick"]{
            let file=tmp.join(format!("assets/minecraft/textures/{path}.png"));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();std::fs::write(file,bytes).unwrap();
        }
        let pack=crate::texpack::load_from_path(&tmp).unwrap();
        for tile in [crate::texture::TILE_CARROT_ON_A_STICK,crate::texture::TILE_PIG_SADDLE]{
            assert_eq!(pack.tile(tile).unwrap_or_else(||panic!("missing local tile {tile}")).pixel(0,0),[21,88,117,255]);
        }
        assert_eq!(pack.item_icon("cenoura no graveto").unwrap().pixel(0,0),[21,88,117,255]);
        std::fs::remove_dir_all(tmp).unwrap();
        println!("PIG_LOCAL_ART_OK saddle=1 rod=1");
    }
    #[test]
    fn pig_reject_juvenile_and_creative_saddle_no_consume(){
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(102);let p=Vec3::new(8.5,150.,8.5);
        app.mobs=vec![Mob::new(MobKind::Pig,p,503)];
        app.mobs[0].breeding=crate::breeding::AnimalAge::Juvenile{until:24000};
        app.survival.mode=GameMode::Creative;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_SADDLE,1));app.survival.inventory.selected=0;
        assert!(!app.try_use_pig(0));assert!(!app.mobs[0].pig_saddled());
        app.mobs[0].breeding=crate::breeding::AnimalAge::Adult;
        assert!(app.try_use_pig(0));assert!(app.mobs[0].pig_saddled());
        assert_eq!(app.held_stack().unwrap().count,1);
        println!("PIG_SADDLE_RULES_OK juvenile=1 creative=1");
    }
}

#[cfg(test)]
#[test]
#[ignore="requer cópia descartável da cena de montaria preparada"]
fn pig_ride_prepared_app() {
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_PIG_ROOT").unwrap());
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.slug=="qa-montaria-de-porco").unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    let id=(1u64<<63)|301;
    let index=|app:&App|app.mobs.iter().position(|m|m.id==id).unwrap();
    app.survival.inventory.selected=0;app.use_right(true);
    assert!(app.mobs[index(&app)].pig_saddled());
    app.survival.inventory.selected=2;app.use_right(true);assert_eq!(app.held_stack().unwrap().count,1);
    app.survival.inventory.selected=4;app.use_right(true);assert_eq!(app.pig_mount,Some(id));
    let start=app.mobs[index(&app)].pos.x;app.player.yaw=-std::f32::consts::FRAC_PI_2;
    for _ in 0..20{app.update(0.05);}
    assert!((app.mobs[index(&app)].pos.x-start).abs()<0.01);
    app.survival.inventory.selected=1;
    for _ in 0..100{app.update(0.05);}
    let end=app.mobs[index(&app)].pos.x;assert!(end>start+1.&&end<12.);
    for _ in 0..20{app.update(0.05);}
    assert!((app.mobs[index(&app)].pos.x-end).abs()<0.01);
    app.keys.insert(KeyCode::ControlLeft);app.update_pig(0.05);app.keys.clear();assert!(app.pig_mount.is_none());
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
    assert!(app.save_game());app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert!(app.mobs[index(&app)].pig_saddled());
    assert_eq!(app.world.pig_saddle_ids(),&[id]);assert_eq!(app.survival.inventory.count_item(ITEM_SADDLE),1);
    println!("GENERAL_PIG_PREPARED_APP_OK saddle=1 no_rod=1 steer=1 wall=1 dismount=1 reopened=1 before_save_unchanged=1");
}
