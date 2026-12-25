//! Real executable Feather Falling QA room on the reconciled G29 source.
//! Only the exact signed T room may activate the typed component.
use super::*;
use crate::{damage_window::DamageWindow, item::{ArmorSlot,ItemComponents},
    pearl_kinematics::{apply_fall_damage_qa,FallDamage},
    save::feather_runtime_room::{self as codec,Session,Rows,Key,Room}};
use std::{fs,path::Path};

#[derive(Default)]
pub(super) struct Runtime{window:DamageWindow,fraction:f64,last:Option<FallDamage>,hits:u32,refused:u32}
impl Runtime{
    pub(super) fn tick(&mut self,dt:f32){
        if !dt.is_finite()||dt<=0.||self.window.remaining()==0{return;}
        self.fraction+=f64::from(dt.min(0.1))*20.;
        let n=self.fraction.floor()as u8;self.fraction-=f64::from(n);
        for _ in 0..n{self.window.tick();}
        if self.window.remaining()==0{self.fraction=0.;}
    }
}
fn core(s:ItemStack)->ItemStack{ItemStack{components:ItemComponents::EMPTY,..s}}
fn level(s:ItemStack,items:&ItemRegistry)->Option<u8>{
    let b=s.components.bytes();
    (ItemComponents::restore_feather(core(s),b,items)==Some(s)).then_some(b[1])
}

impl App{
    pub(super) fn feather_room_damage(&mut self,raw:f32)->bool{
        if !self.feather_room_active||self.base_seed!=codec::SEED||!codec::scope_world(&self.world)
            ||self.current_world.as_ref().is_none_or(|e|Session::room(&e.save_path)!=Some(Room::Feather)){return false;}
        let Some(boot)=self.survival.armor[ArmorSlot::Boots as usize]else{return false;};
        let Some(n)=level(boot,&self.items)else{return false;};
        let t=&mut self.feather_room_runtime;
        let hit=apply_fall_damage_qa(&mut self.survival,&mut t.window,raw,n);
        if hit.is_some(){t.hits=t.hits.saturating_add(1);t.last=hit;}
        else{t.refused=t.refused.saturating_add(1);}
        true
    }
    pub(super) fn feather_unsupported_ui(&self)->bool{
        // The room certifies personal inventory, equipment, chest and
        // dropper only. Ordinary T worlds never enter this guard.
        self.horse_equipment_open.is_some()||self.ender_chest_open.is_some()||self.hopper_qa_open.is_some()
            ||self.shulker_box_open.is_some()||self.trade_open.is_some()||self.terminal_open.is_some()
            ||self.cpu_open.is_some()||self.enchant_open.is_some()||self.anvil_open.is_some()||self.smithing_open.is_some()
            ||self.brewing_open.is_some()||self.furnace_open.is_some()||self.machine_open.is_some()
            ||self.craft_grid.width!=2||self.craft_grid.height!=2
    }
    fn feather_rows(&self)->Option<Rows>{
        let room=Session::room(&self.current_world.as_ref()?.save_path)?;
        if !self.feather_room_active||!room.world(&self.world)||self.base_seed!=room.seed()
            ||self.ui_open||self.cursor_stack.is_some()||self.craft_grid.cells.iter().any(Option::is_some)
            ||self.cpu_grid.iter().any(Option::is_some)||self.trade_session.inputs.iter().any(Option::is_some)
            ||[self.smithing.template,self.smithing.base,self.smithing.addition].into_iter().any(|s|s.is_some())
            ||self.shulker_session.is_some()||self.city_profile.is_some()||self.phantom_timing.is_some()
            ||self.advancement_session.is_some()||self.eco.is_some()||self.eco_texto.is_some(){return None;}
        #[cfg(feature="qa-pearl-runtime")]
        if self.pearl_test.is_some(){return None;}
        #[cfg(feature="qa-omen-app")]
        if self.omen_app.is_some(){return None;}
        #[cfg(feature="qa-regional-clock-prototype")]
        if self.regional_clock_session.is_some(){return None;}
        let mut rows=Rows::new();
        #[cfg(feature="qa-mending-native-rod-acquisition")]
        let mut native_rows=Vec::new();
        let mut push=|key:Key,s:ItemStack|->Option<()>{
            if s.components.is_empty(){
                // Independent XEN claims are not stripped into ICM1.
                // Certify their live carrier exactly; the native writer
                // still refuses any unsupported carrier or unprojected
                // extended metadata. Never discard an unknown claim.
                #[cfg(feature="qa-mending-native-rod-acquisition")]
                if !s.enchants.extended().is_empty(){
                    if room!=Room::Rod||!matches!(key,Key::Inventory(_)|Key::Chest{..}|Key::Drop{..})
                        ||!save::native_mending_rod_valid(s,&self.items){return None;}
                    native_rows.push(s);
                }
                return Some(());
            }
            if room.restore(core(s),s.components.bytes(),&self.items)!=Some(s){return None;}
            if rows.insert(key,s).is_some(){return None;}Some(())
        };
        for (i,s) in self.survival.inventory.slots.iter().enumerate(){if let Some(s)=s{push(Key::Inventory(i as u16),*s)?;}}
        for (i,s) in self.survival.armor.iter().enumerate(){
            let Some(s)=s else{continue;};
            if self.items.get(s.item).and_then(|d|d.armor).is_none_or(|a|a.slot as usize!=i){return None;}
            if !s.components.is_empty()&&(!room.permits_equipment()||i!=ArmorSlot::Boots as usize){return None;}
            if i==ArmorSlot::Boots as usize{push(Key::Equipment{slot:i as u8},*s)?;}
        }
        let dim=self.world.dimension.id();
        for (&p,c) in &self.chests{
            for (i,s) in c.slots.iter().enumerate(){if let Some(s)=s{
                if !s.components.is_empty()&&(!self.world.is_resident(p)||!(crate::block::is_chest(self.world.get_block(p))||crate::barrel::is_barrel(self.world.get_block(p)))){return None;}
                push(Key::Chest{dim,pos:[p.x,p.y,p.z],slot:i as u8},*s)?;
            }}
        }
        for (i,d) in self.drops.iter().enumerate(){push(Key::Drop{dim,row:u16::try_from(i).ok()?},d.stack)?;}
        for (&p,c) in &self.world.dispensers.inventories{
            for (i,s) in c.slots.iter().enumerate(){if let Some(s)=s{
                if !s.components.is_empty()&&(!self.world.is_resident(p)||crate::dispenser::state(self.world.get_block(p)).is_none()){return None;}
                push(Key::Machine{dim,pos:[p.x,p.y,p.z],slot:i as u8},*s)?;
            }}
        }
        if rows.len()>1024{return None;}
        // Every typed value in live/archived unsupported carriers must be
        // absent. Other ordinary world content may persist unchanged.
        let mut claims=Vec::new();save::collect_typed_survival(&self.survival,&mut claims);
        let extras=save::SaveExtras{furnaces:&self.furnaces,chests:&self.chests,button_timers:self.redstone.button_timers(),
            enchanting:&self.enchanting,anvils:&self.anvils,tech:Some(&self.tech),village:Some(save::VillageSave{state:&self.village,mobs:&self.mobs}),
            endgame:Some(&self.endgame),structures:Some(&self.structures),brewing:Some(&self.brewing),wither:self.wither.as_ref(),beacons:Some(&self.beacons)};
        save::collect_typed_dim(&self.world,&extras,Some(&self.drops),&mut claims);
        if self.world.drop_records().iter().any(|d|!d.stack.components.is_empty())
            ||self.campfires.records().any(|r|r.slots.iter().flatten().any(|s|!s.input.components.is_empty())){return None;}
        for d in &self.inactive{
            let extras=save::SaveExtras{furnaces:&d.furnaces,chests:&d.chests,button_timers:d.redstone.button_timers(),
                enchanting:&d.enchanting,anvils:&d.anvils,tech:Some(&d.tech),village:Some(save::VillageSave{state:&d.village,mobs:&d.mobs}),
                endgame:Some(&d.endgame),structures:Some(&d.structures),brewing:Some(&d.brewing),wither:d.wither.as_ref(),beacons:Some(&d.beacons)};
            save::collect_typed_dim(&d.world,&extras,Some(&d.drops),&mut claims);
            if d.world.drop_records().iter().any(|r|!r.stack.components.is_empty())
                ||d.campfires.records().any(|r|r.slots.iter().flatten().any(|s|!s.input.components.is_empty())){return None;}
        }
        // Exact multiset comparison, including duplicate equal values.
        for s in rows.values(){let i=claims.iter().position(|v|v==s)?;claims.swap_remove(i);}
        #[cfg(feature="qa-mending-native-rod-acquisition")]
        for s in &native_rows{let i=claims.iter().position(|v|v==s)?;claims.swap_remove(i);}
        if !claims.is_empty(){return None;}Some(rows)
    }
    fn feather_live_slot(&mut self,key:Key)->Option<&mut ItemStack>{
        let dim=self.world.dimension.id();
        match key{
            Key::Inventory(i)=>self.survival.inventory.slots.get_mut(i as usize)?.as_mut(),
            Key::Equipment{slot}if slot==ArmorSlot::Boots as u8=>self.survival.armor.get_mut(slot as usize)?.as_mut(),
            Key::Chest{dim:d,pos:[x,y,z],slot}if d==dim=>self.chests.get_mut(&IVec3::new(x,y,z))?.slots.get_mut(slot as usize)?.as_mut(),
            Key::Drop{dim:d,row}if d==dim=>Some(&mut self.drops.get_mut(row as usize)?.stack),
            Key::Machine{dim:d,pos:[x,y,z],slot}if d==dim=>self.world.dispensers.inventories.get_mut(&IVec3::new(x,y,z))?.slots.get_mut(slot as usize)?.as_mut(),
            _=>None,
        }
    }
    pub(super) fn save_feather_room(&mut self)->bool{
        let Some(path)=self.current_world.as_ref().map(|e|e.save_path.clone())else{return false;};
        let Some(session)=Session::authorize(&path)else{
            self.show_error("NÃO DEU PARA SALVAR","Sala QA de componentes sem assinatura válida. O arquivo anterior foi mantido.".into(),ShellScreen::Paused);return false;
        };
        // Actual close returns transient cursor/craft inputs to supported
        // inventory/drop paths before the frozen snapshot.
        self.close_ui();
        #[cfg(feature="qa-rod-runtime-room")]
        if Session::room(&path)==Some(Room::Rod){self.fishing.cancel();self.fish_acc=0.;self.fishing_use_elapsed=None;}
        let Some(rows)=self.feather_rows()else{
            self.show_error("NÃO DEU PARA SALVAR","Retire o item tipado de uma estação não certificada e volte à sala QA. O arquivo anterior foi mantido.".into(),ShellScreen::Paused);return false;
        };
        for (&key,&s) in &rows{if self.feather_live_slot(key).copied()!=Some(s){return false;}}
        for (&key,&s) in &rows{*self.feather_live_slot(key).expect("validated path")=core(s);}
        let result=self.save_game_native(None,Some((&session,&rows)));
        for (&key,&s) in &rows{
            let slot=self.feather_live_slot(key).expect("save cannot transfer supported slot");
            assert_eq!(*slot,core(s));*slot=s;
        }
        result
    }
}
pub fn feather_room_prepare(root:&Path)->Result<(),String>{codec::prepare_fresh_stage(root)}
#[cfg(feature="qa-rod-runtime-room")]
pub fn rod_room_prepare(root:&Path)->Result<(),String>{codec::prepare_fresh_stage_for(root,Room::Rod)}

fn center((l,b,r,t):crate::hud::Rect)->(f32,f32){((l+r)*0.5,(b+t)*0.5)}
fn near(a:f32,b:f32){assert!((a-b).abs()<1e-4,"{a} != {b}");}
fn menu_open(app:&mut App)->Result<(),String>{
    app.refresh_worlds();
    let shown=app.worlds.iter().find(|e|e.slug==codec::SLUG).ok_or("Sala Queda suave ausente")?.clone();
    app.start_loading("Abrir Queda suave",PendingAction::Open(shown));for _ in 0..5{app.shell_after_draw();}
    if app.screen!=ShellScreen::Playing||!app.feather_room_active||app.current_world.as_ref().is_none_or(|e|Session::room(&e.save_path)!=Some(Room::Feather)){return Err(app.error_message.clone());}Ok(())
}
fn save_reopen(app:&mut App)->Result<(),String>{
    app.save_and_title();if app.screen!=ShellScreen::Title{return Err(app.error_message.clone());}
    menu_open(app)
}
fn equip(app:&mut App,i:usize,boot:ItemStack){
    app.open_ui(2,2);let layout=crate::hud::java_inventory_layout(1280,720);
    app.mouse_ndc=center(layout.inventory[i]);app.personal_inventory_click(&layout,false);
    assert_eq!(app.cursor_stack,Some(boot));
    let helmet=app.survival.armor[0];
    app.mouse_ndc=center(layout.equipment.unwrap()[0]);app.personal_inventory_click(&layout,false);
    assert_eq!(app.cursor_stack,Some(boot));assert_eq!(app.survival.armor[0],helmet);
    app.mouse_ndc=center(layout.equipment.unwrap()[3]);app.personal_inventory_click(&layout,false);
    assert_eq!(app.survival.armor[3],Some(boot));assert!(app.cursor_stack.is_none());app.close_ui();
}
fn unequip(app:&mut App,i:usize,boot:ItemStack){
    app.open_ui(2,2);let layout=crate::hud::java_inventory_layout(1280,720);
    app.mouse_ndc=center(layout.equipment.unwrap()[3]);app.personal_inventory_click(&layout,false);
    assert_eq!(app.cursor_stack,Some(boot));assert!(app.survival.armor[3].is_none());
    app.mouse_ndc=center(layout.inventory[i]);app.personal_inventory_click(&layout,false);
    assert_eq!(app.survival.inventory.slots[i],Some(boot));assert!(app.cursor_stack.is_none());app.close_ui();
}
fn land(app:&mut App){
    app.player=Player::new(Vec3::new(2.5,161.2,2.5));app.player.vel.y=-6.;
    app.was_on_ground=false;app.fall_peak_y=169.;app.keys.clear();app.update(0.05);assert!(app.player.on_ground);
}
fn pearl(app:&mut App){
    app.player=Player::new(Vec3::new(2.5,161.,2.5));app.player.yaw=-std::f32::consts::FRAC_PI_2;
    app.survival.inventory.selected=4;let before=app.survival.inventory.count_item(ITEM_ENDER_PEARL);
    app.use_right(true);assert_eq!(app.survival.inventory.count_item(ITEM_ENDER_PEARL),before-1);
    assert_eq!(app.endgame.projectiles.len(),1);
    for _ in 0..15{if app.endgame.projectiles.is_empty(){break;}app.tick_projectiles(0.05,false);}
    assert!(app.endgame.projectiles.is_empty());assert!(app.player.pos.x>4.&&app.player.pos.x<9.);
}
pub fn feather_room_process_probe()->Result<(),String>{
    let root=crate::launch_root::authenticated_feather_root().ok_or("Queda suave exige T autenticado")?;
    let path=root.join("mundos").join(codec::SLUG).join(crate::shell::WORLD_SAVE_FILE);
    let mut app=App::build(||AudioEngine::without_output_for_qa(root.join("feather-probe-audio.cfg")));
    menu_open(&mut app)?;
    let mut boots=Vec::new();
    for i in 0..4{
        let s=app.survival.inventory.slots[i].ok_or("Fixture sem bota")?;
        if level(s,&app.items)!=Some(i as u8+1)||s.durability!=Some(77){return Err("Fixture não está de fábrica".into());}
        boots.push(s);
    }
    if app.survival.health!=20.||app.survival.inventory.count_item(ITEM_ENDER_PEARL)!=16
        ||app.survival.armor.iter().any(Option::is_some){return Err("Fixture de fábrica exigida".into());}
    let original=fs::read(&path).map_err(|e|e.to_string())?;
    assert!(save::game_from_bytes(&original).is_err());
    // Invalid carrier and marker must refuse before first disk write.
    app.survival.armor[0]=Some(boots[0]);assert!(!app.save_game());app.survival.armor[0]=None;
    assert_eq!(fs::read(&path).unwrap(),original);app.goto(ShellScreen::Playing);
    let marker=path.parent().unwrap().join("qa-feather-room.txt");let signed=fs::read(&marker).unwrap();
    fs::write(&marker,b"wrong marker").unwrap();assert!(!app.save_game());assert_eq!(fs::read(&path).unwrap(),original);
    fs::write(&marker,signed).unwrap();app.goto(ShellScreen::Playing);
    let state=(app.world.dimension,app.player.pos);app.travel_through_portal();app.travel_through_final_portal();
    assert_eq!((app.world.dimension,app.player.pos),state);
    // The runtime fixture starts below natural healing threshold. No HP
    // adjustment after hits, no fake armor wear or window advance.
    let mut expected=20.;
    for (i,&boot) in boots.iter().enumerate(){
        if i>0{unequip(&mut app,i-1,boots[i-1]);}
        equip(&mut app,i,boot);save_reopen(&mut app)?;near(app.survival.health,expected);
        assert_eq!(app.survival.armor[3],Some(boot));
        let bytes=fs::read(&path).unwrap();let (native,_)=codec::decode(&bytes,&app.items).map_err(|e|e.to_string())?;
        let plain=save::game_from_bytes(&native).unwrap().player.unwrap().survival.armor[3];
        assert_eq!(plain,Some(core(boot)));assert!(save::game_from_bytes(&bytes).is_err());
        land(&mut app);
        let hit=app.feather_room_runtime.last.ok_or("Queda sem componente aplicado")?;
        let damage=5.*(1.-f32::from(1+3*(i as u8+1))/25.);
        near(hit.admitted_raw,5.);near(hit.reduced,damage);near(hit.health_lost,damage);
        expected-=damage;near(app.survival.health,expected);assert_eq!(app.survival.armor[3],Some(boot));
        if i==3{
            pearl(&mut app);assert_eq!(app.feather_room_runtime.refused,1);near(app.survival.health,expected);
            app.player=Player::new(Vec3::new(2.5,161.,2.5));app.player.on_ground=true;app.was_on_ground=true;app.fall_peak_y=161.;
            for _ in 0..10{app.update(0.05);}
            pearl(&mut app);near(app.feather_room_runtime.last.unwrap().health_lost,damage);
            expected-=damage;near(app.survival.health,expected);
            assert_eq!(app.survival.armor[3],Some(boot));assert_eq!(app.survival.inventory.count_item(ITEM_ENDER_PEARL),14);
        }
        save_reopen(&mut app)?;near(app.survival.health,expected);assert_eq!(app.survival.armor[3],Some(boot));
    }
    println!("FEATHER_RUNTIME_PROCESS_OK T=1 equip=4 unequip=3 menu_reopen=8 landing=4 pearl=1 shared_window=1 tick10=1 wear=0 marker_refused=1 wrong_slot=1 portals_refused=2 legacy_reader_refused=4 final_health={expected:.2}");
    Ok(())
}
