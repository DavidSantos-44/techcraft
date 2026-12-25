//! Ordinary represented rebolo subset, only in authenticated disposable T or tests.
use super::*;
impl App {
    pub(super) fn grindstone_qa_open(&self)->bool{
        #[cfg(any(all(test,feature="qa-grindstone-app"),feature="qa-grindstone-runtime"))]{return self.ui_open&&self.grindstone_qa.is_some();}
        #[cfg(not(any(all(test,feature="qa-grindstone-app"),feature="qa-grindstone-runtime")))]{false}
    }
    pub(super) fn grindstone_qa_vertices(&self)->Vec<HudVertex>{
        #[cfg(any(all(test,feature="qa-grindstone-app"),feature="qa-grindstone-runtime"))]{
            if let Some(s)=&self.grindstone_qa{
                let layout=self.grindstone_qa_layout();
                return crate::hud::build_grindstone_ui(self.aspect(),&layout,&self.survival.inventory.slots.map(|v|self.slot_view(v)),
                    s.station.inputs.map(|v|self.slot_view(v)),self.slot_view(s.station.preview(&self.items).map(|p|p.output)),
                    self.cursor_stack.map(|v|self.slot_view(Some(v))),self.mouse_ndc,crate::texpack::global());
            }
        }
        Vec::new()
    }
}
#[cfg(any(all(test,feature="qa-grindstone-app"),feature="qa-grindstone-runtime"))]
pub(super) struct Session{pub at:IVec3,pub station:crate::grindstone::Station}
#[cfg(any(all(test,feature="qa-grindstone-app"),feature="qa-grindstone-runtime"))]
impl App{
    pub(super) fn grindstone_station_reachable(&self,at:IVec3)->bool{
        let p=Vec3::new(at.x as f32+0.5,at.y as f32+0.5,at.z as f32+0.5);
        let d=self.player.pos-p;
        self.world.get_block(at)==crate::block::GRINDSTONE&&d.dot(d)<=64.
    }
    pub(super) fn grindstone_scope(&self,at:IVec3)->bool{
        #[cfg(feature="qa-golem-creation-app")]
        if self.golem_creation_session.is_some(){return false;}
        if !self.grindstone_station_reachable(at){return false;}
        #[cfg(all(test,feature="qa-grindstone-app"))]
        if self.grindstone_trial{return true;}
        #[cfg(feature="qa-grindstone-runtime")]
        {return at==ROOM_AT&&self.base_seed==ROOM_SEED&&self.world.seed==ROOM_SEED
            &&self.world.dimension==Dimension::Overworld&&self.world.get_block(ROOM_MARK)==crate::block::GLOWSTONE
            &&self.survival.mode==GameMode::Survival
            &&self.current_world.as_ref().is_some_and(|e|crate::launch_root::grindstone_room_matches(&e.save_path));}
        #[cfg(not(feature="qa-grindstone-runtime"))] false
    }
    pub(super) fn open_grindstone_qa(&mut self,at:IVec3){
        if !self.grindstone_scope(at){return;}
        self.open_ui(2,2);self.grindstone_qa=Some(Session{at,station:Default::default()});
    }
    fn grindstone_qa_layout(&self)->crate::hud::GrindstoneLayout{
        let (w,h)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));
        crate::hud::java_grindstone_layout(w,h)
    }
    pub(super) fn grindstone_qa_click(&mut self,right:bool){
        use crate::hud::GrindstoneHit::*;
        let layout=self.grindstone_qa_layout();let Some(hit)=crate::hud::grindstone_hit(&layout,self.mouse_ndc)else{return;};
        let Some(mut s)=self.grindstone_qa.take()else{return;};
        if !self.grindstone_scope(s.at){
            self.grindstone_qa=Some(s);self.close_ui();return;
        }
        let shift=!right&&ui_shift_pressed(self.mod_keys());
        match hit{
            Inventory(i) if shift&&self.cursor_stack.is_none()=>{
                if let Some(value)=self.survival.inventory.slots[i]{
                    if crate::grindstone::accepts(value,&self.items){
                        if let Some(at)=s.station.inputs.iter().position(Option::is_none){s.station.inputs[at]=self.survival.inventory.slots[i].take();}
                        else{
                            let target=if i<9 {&mut self.survival.inventory.slots[9..36]}else{&mut self.survival.inventory.slots[0..9]};
                            let left=crate::item::add_to_slots(target,value,&self.items);self.survival.inventory.slots[i]=left;
                        }
                    }
                }
            },
            Inventory(i)=>{self.cursor_stack=self.survival.inventory.click_slot(i,self.cursor_stack.take(),right,&self.items);}
            Input(i) if shift&&self.cursor_stack.is_none()=>{
                if let Some(value)=s.station.inputs[i]{
                    s.station.inputs[i]=self.survival.inventory.add(value,&self.items);
                }
            },
            Input(i)=>{
                if self.cursor_stack.is_none_or(|v|crate::grindstone::accepts(v,&self.items)){
                    self.cursor_stack=crate::item::click_stack_slot(&mut s.station.inputs[i],self.cursor_stack.take(),right,&self.items);
                }
            },
            Output=>{
                // Reserve worst exact orb count across the legal XP range
                // before any draw/item debit; native archive must still fit.
                if s.station.preview(&self.items).is_some_and(|p|self.orbs.len().saturating_add(crate::grindstone::max_orb_count(p))>crate::drops::XP_ORB_ARCHIVE_LIMIT){
                    self.grindstone_qa=Some(s);return;
                }
                let rng=&mut self.grindstone_rng;
                let receipt=if shift{s.station.take_inventory(&mut self.survival.inventory,&self.items,|n|rng.draw(n))}
                    else{s.station.take_cursor(&mut self.cursor_stack,&self.items,|n|rng.draw(n))};
                if let Some(got)=receipt{
                    // Real XP orbs at the block center, not invented levels
                    // or direct award. Existing native drop archive owns them.
                    let p=Vec3::new(s.at.x as f32+0.5,s.at.y as f32+0.5,s.at.z as f32+0.5);
                    self.orbs.extend(crate::grindstone::xp_values(got.xp).into_iter().map(|n|XpOrb::new(n,p)));
                }
            }
        }
        self.grindstone_qa=Some(s);
    }
    pub(super) fn grindstone_qa_drop(&mut self){
        use crate::hud::GrindstoneHit::*;
        if self.grindstone_qa.as_ref().is_some_and(|s|!self.grindstone_scope(s.at)){self.close_ui();return;}
        if self.cursor_stack.is_some(){return;}
        let hit=crate::hud::grindstone_hit(&self.grindstone_qa_layout(),self.mouse_ndc);
        let all=sneak_pressed(self.mod_keys());
        let stack=match hit{
            Some(Inventory(i))=>take_for_drop(&mut self.survival.inventory.slots[i],all),
            Some(Input(i))=>self.grindstone_qa.as_mut().and_then(|s|take_for_drop(&mut s.station.inputs[i],all)),
            _=>None, // Q on output not certified; never falls through to hotbar.
        };
        if let Some(s)=stack{self.drop_stack(s,3.);}
    }
}

#[cfg(all(test,feature="qa-grindstone-app"))]
#[test]
fn grindstone_real_app_click_repair_xp_and_native_reopen(){
    use crate::{block::GRINDSTONE,enchant::Enchantment,item::{ItemName,ITEM_IRON_PICKAXE,ITEM_ENCHANTED_BOOK,ITEM_BOOK,ITEM_FISHING_ROD,ITEM_STONE}};
    use std::fs;
    const SEED:u64=93031;
    const AT:IVec3=IVec3::new(8,150,8);
    let dir=std::env::temp_dir().join(format!("tc-grindstone-app-{}",std::process::id()));
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
    let entry=WorldEntry{name:"QA Rebolo".into(),slug:"qa-grindstone-test".into(),dir:dir.clone(),save_path:path.clone(),seed:Some(SEED),mode:None,size_bytes:0,modified_unix:None};
    let mut app=Box::new(App::build(AudioEngine::silent_for_test));
    app.world=World::new(SEED);app.base_seed=SEED;app.inactive.clear();
    app.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for x in 5..12{for z in 6..14{app.world.set_block_quiet(IVec3::new(x,149,z),STONE);}}
    app.world.set_block_quiet(AT,GRINDSTONE);app.survival=SurvivalState::new();app.survival.mode=GameMode::Survival;
    app.player=Player::new(Vec3::new(8.5,150.,11.5));app.spawn=app.player.pos;
    app.current_world=Some(entry.clone());app.eco=None;app.eco_texto=None;app.mobs.clear();app.drops.clear();app.orbs.clear();
    app.screen=ShellScreen::Playing;app.grabbed=true;
    crate::shell::write_world_meta(&entry).unwrap();
    let aim=|a:&mut App|{
        let d=Vec3::new(AT.x as f32+0.5,AT.y as f32+0.5,AT.z as f32+0.5)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    aim(&mut app);app.survival.inventory.selected=8;app.use_right(true);
    assert!(!app.grindstone_qa_open());assert!(!app.ui_open);
    app.grindstone_trial=true;
    let open=|a:&mut App|{
        a.survival.inventory.selected=8;a.grabbed=true;aim(a);a.use_right(true);
        assert!(a.grindstone_qa_open(),"actual block interaction");assert_eq!(a.grindstone_qa.as_ref().unwrap().at,AT);
        assert!(!a.grindstone_qa_vertices().is_empty());
    };
    let tap=|a:&mut App,r:crate::hud::Rect|{
        a.mouse_ndc=((r.0+r.2)*0.5,(r.1+r.3)*0.5);a.ui_click(false);
    };
    let place=|a:&mut App,i:usize,target:usize|{
        let l=a.grindstone_qa_layout();tap(a,l.inventory[i]);tap(a,l.inputs[target]);
        assert!(a.cursor_stack.is_none());
    };
    let amount=|a:&App|a.orbs.iter().map(|o|o.amount).sum::<u32>();
    let mut left=ItemStack::new(&app.items,ITEM_IRON_PICKAXE,1);left.durability=Some(30);left.name=ItemName::new("Primeiro");
    left.enchants.set(Enchantment::Efficiency,3);left.enchants.set(Enchantment::Unbreaking,2);
    let mut right=ItemStack::new(&app.items,ITEM_IRON_PICKAXE,1);right.durability=Some(40);right.name=ItemName::new("Segundo");
    right.enchants.set(Enchantment::Efficiency,2);
    app.survival.inventory.slots[0]=Some(left);app.survival.inventory.slots[1]=Some(right);
    app.survival.inventory.slots[2]=Some(ItemStack::new(&app.items,ITEM_STONE,1));
    open(&mut app);place(&mut app,0,0);place(&mut app,1,1);
    let l=app.grindstone_qa_layout();let p=app.grindstone_qa.as_ref().unwrap().station.preview(&app.items).unwrap();
    assert_eq!(p.output.durability,Some(82));assert_eq!(p.output.name,left.name);assert_eq!(p.xp_bounds(),(23,45));
    assert!(p.output.enchants.is_empty());assert!(app.orbs.is_empty());
    let frozen=app.grindstone_qa.as_ref().unwrap().station;
    // Actual occupied cursor refusal, nothing consumed.
    tap(&mut app,l.inventory[2]);tap(&mut app,l.output);assert_eq!(app.grindstone_qa.as_ref().unwrap().station,frozen);
    assert!(app.orbs.is_empty());tap(&mut app,l.inventory[2]);assert!(app.cursor_stack.is_none());
    // Full-inventory synthetic setup only; actual shift click must refuse
    // without consuming items or delivering XP. Restore only injected cells.
    let inv=app.survival.inventory.clone();
    for s in &mut app.survival.inventory.slots{if s.is_none(){*s=Some(ItemStack::new(&app.items,ITEM_STONE,64));}}
    let full=app.survival.inventory.clone();
    app.keys.insert(KeyCode::ShiftLeft);tap(&mut app,l.output);app.keys.remove(&KeyCode::ShiftLeft);
    assert_eq!(app.survival.inventory,full);assert_eq!(app.grindstone_qa.as_ref().unwrap().station,frozen);assert!(app.orbs.is_empty());
    app.survival.inventory=inv;
    let orb=XpOrb::new(1,Vec3::new(8.5,150.5,8.5));
    app.orbs=vec![orb;crate::drops::XP_ORB_ARCHIVE_LIMIT];
    tap(&mut app,l.output);assert_eq!(app.grindstone_qa.as_ref().unwrap().station,frozen);
    assert!(app.cursor_stack.is_none());assert_eq!(app.orbs.len(),crate::drops::XP_ORB_ARCHIVE_LIMIT);app.orbs.clear();
    app.keys.insert(KeyCode::ShiftLeft);tap(&mut app,l.output);app.keys.remove(&KeyCode::ShiftLeft);
    assert!(app.survival.inventory.slots.contains(&Some(p.output)));assert_eq!(app.grindstone_qa.as_ref().unwrap().station.inputs,[None;2]);
    let repair_xp=amount(&app);assert_eq!(app.orbs.iter().map(|o|o.amount).collect::<Vec<_>>(),crate::grindstone::xp_values(repair_xp));assert!((23..=45).contains(&repair_xp));assert_eq!(app.survival.experience.total,0);
    tap(&mut app,l.output);assert_eq!(amount(&app),repair_xp);assert!(app.cursor_stack.is_none());
    assert!(app.close_ui_key(KeyCode::Escape));assert!(!app.ui_open);
    // Single book conversion, including exact custom name.
    let mut book=ItemStack::new(&app.items,ITEM_ENCHANTED_BOOK,1);book.name=ItemName::new("Meu livro");
    book.enchants.set(Enchantment::SilkTouch,1);app.survival.inventory.slots[3]=Some(book);
    open(&mut app);place(&mut app,3,1);let l=app.grindstone_qa_layout();tap(&mut app,l.output);
    let converted=ItemStack{name:book.name,..ItemStack::new(&app.items,ITEM_BOOK,1)};
    assert_eq!(app.cursor_stack,Some(converted));tap(&mut app,l.inventory[3]);
    let book_xp=amount(&app)-repair_xp;assert!((8..=15).contains(&book_xp));assert!(app.close_ui_key(KeyCode::Escape));
    // Plain two-item repair pays no XP and output Q cannot debit.
    let r1=ItemStack{durability:Some(20),..ItemStack::new(&app.items,ITEM_FISHING_ROD,1)};
    let r2=ItemStack{durability:Some(30),..r1};
    app.survival.inventory.slots[4]=Some(r1);app.survival.inventory.slots[5]=Some(r2);
    open(&mut app);place(&mut app,4,0);place(&mut app,5,1);let l=app.grindstone_qa_layout();
    app.mouse_ndc=((l.output.0+l.output.2)*0.5,(l.output.1+l.output.3)*0.5);app.drop_key();
    assert_eq!(app.grindstone_qa.as_ref().unwrap().station.inputs,[Some(r1),Some(r2)]);
    tap(&mut app,l.output);let repaired_rod=ItemStack{durability:Some(53),..r1};assert_eq!(app.cursor_stack,Some(repaired_rod));
    tap(&mut app,l.inventory[4]);assert_eq!(amount(&app),repair_xp+book_xp);assert!(app.close_ui_key(KeyCode::Escape));
    // Leave an unclaimed input, close/save with a full inventory, and
    // require native persisted drop rather than erased/duplicated item.
    let mut pending=ItemStack::new(&app.items,ITEM_ENCHANTED_BOOK,1);pending.enchants.set(Enchantment::Fortune,2);pending.name=ItemName::new("Pendente");
    app.survival.inventory.slots[6]=Some(pending);
    open(&mut app);place(&mut app,6,0);
    for slot in &mut app.survival.inventory.slots{if slot.is_none(){*slot=Some(ItemStack::new(&app.items,ITEM_STONE,64));}}
    let xp=amount(&app);let inv=app.survival.inventory.clone();assert!(app.drops.is_empty());
    app.save_and_title();assert_eq!(app.screen,ShellScreen::Title,"{}",app.error_message);
    let bytes=fs::read(&path).unwrap();let game=save::game_from_bytes(&bytes).unwrap();
    assert_eq!(game.world.get_block(AT),GRINDSTONE);
    assert_eq!(game.player.as_ref().unwrap().survival.inventory,inv);
    assert_eq!(game.world.drop_records().iter().filter(|d|d.stack==pending).count(),1);
    assert_eq!(game.world.orb_records().iter().map(|o|o.amount).sum::<u32>(),xp);
    app.start_loading("Abrir QA Rebolo",PendingAction::Open(entry.clone()));for _ in 0..5{app.shell_after_draw();}
    assert_eq!(app.screen,ShellScreen::Playing,"{}",app.error_message);assert!(!app.grindstone_qa_open());
    assert_eq!(app.survival.inventory,inv);assert_eq!(amount(&app),xp);
    assert_eq!(app.drops.iter().filter(|d|d.stack==pending).count(),1);
    assert!(app.survival.inventory.slots.contains(&Some(p.output))&&app.survival.inventory.slots.contains(&Some(converted))&&app.survival.inventory.slots.contains(&Some(repaired_rod)));
    assert_eq!(app.survival.experience.total,0);
    // Actual save again, no second reward or duplicate pending input.
    assert!(app.save_game());let game=save::game_from_bytes(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(game.world.drop_records().iter().filter(|d|d.stack==pending).count(),1);
    assert_eq!(game.world.orb_records().iter().map(|o|o.amount).sum::<u32>(),xp);
    println!("GRINDSTONE_APP_OK opens=4 repair_remaining=82 book=1 rod=53 xp={xp} repair_xp={repair_xp} book_xp={book_xp} no_levels_debit=1 full_shift_refused=1 occupied_refused=1 duplicate_refused=1 native_reopen=1 pending_drop=1 repeated_save=1 orb_cap_refused=1 curse_unrepresented=1");
}

#[cfg(feature="qa-grindstone-runtime")]
const ROOM_SEED:u64=93031;
#[cfg(feature="qa-grindstone-runtime")]
const ROOM_AT:IVec3=IVec3::new(8,150,8);
#[cfg(feature="qa-grindstone-runtime")]
const ROOM_MARK:IVec3=IVec3::new(8,149,7);
#[cfg(feature="qa-grindstone-runtime")]
fn room_inventory(items:&ItemRegistry)->SurvivalState{
    use crate::{enchant::Enchantment,item::{ItemName,ITEM_IRON_PICKAXE,ITEM_ENCHANTED_BOOK,ITEM_FISHING_ROD,ITEM_STONE}};
    let mut s=SurvivalState::new();s.mode=GameMode::Survival;
    let mut a=ItemStack::new(items,ITEM_IRON_PICKAXE,1);a.durability=Some(30);a.name=ItemName::new("Primeiro");
    a.enchants.set(Enchantment::Efficiency,3);a.enchants.set(Enchantment::Unbreaking,2);
    let mut b=ItemStack::new(items,ITEM_IRON_PICKAXE,1);b.durability=Some(40);b.name=ItemName::new("Segundo");
    b.enchants.set(Enchantment::Efficiency,2);
    let mut book=ItemStack::new(items,ITEM_ENCHANTED_BOOK,1);book.enchants.set(Enchantment::SilkTouch,1);book.name=ItemName::new("Meu livro");
    let r1=ItemStack{durability:Some(20),..ItemStack::new(items,ITEM_FISHING_ROD,1)};
    let r2=ItemStack{durability:Some(30),..r1};
    let mut pending=ItemStack::new(items,ITEM_ENCHANTED_BOOK,1);pending.enchants.set(Enchantment::Fortune,2);pending.name=ItemName::new("Pendente");
    for (i,v) in [a,b,book,r1,r2,pending,ItemStack::new(items,ITEM_STONE,1)].into_iter().enumerate(){s.inventory.slots[i]=Some(v);}
    s
}

/// Fresh native fixture only; existing IDs, no copied Java assets.
#[cfg(feature="qa-grindstone-runtime")]
pub fn grindstone_room_prepare(root:&Path)->Result<(),String>{
    use std::fs;
    if !root.is_absolute()||root.symlink_metadata().is_ok()
        ||root.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir))
        ||root.parent().is_none_or(|p|!p.symlink_metadata().is_ok_and(|m|{
            #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
            m.is_dir()&&!m.file_type().is_symlink()
        })){return Err("Fresh absolute QA stage required".into());}
    fs::create_dir(root).map_err(|e|e.to_string())?;
    let result=(||->Result<(),String>{
        let dir=root.join("mundos/qa-rebolo");fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
        let mut world=World::new(ROOM_SEED);world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
        for x in 0..16{for z in 0..16{for y in 149..=155{
            let b=if y==149||x==0||x==15||z==0||z==15{STONE}
                else if y==155{if (x+z)%4==0{crate::block::GLOWSTONE}else{STONE}}else{crate::block::AIR};
            world.set_block_quiet(IVec3::new(x,y,z),b);
        }}}
        world.set_block_quiet(ROOM_AT,crate::block::GRINDSTONE);world.set_block_quiet(ROOM_MARK,crate::block::GLOWSTONE);
        let p=Vec3::new(8.5,150.,11.5);
        let player=save::PlayerSave::new(p,0.,0.,p,room_inventory(&ItemRegistry::new()));
        let bytes=save::game_to_bytes(&world,Some(&player),&HashMap::new());
        let decoded=save::game_from_bytes(&bytes).map_err(|e|format!("{e:?}"))?;
        if decoded.base_seed!=ROOM_SEED||decoded.world.get_block(ROOM_AT)!=crate::block::GRINDSTONE{return Err("Native fixture mismatch".into());}
        let create=|p:&Path,b:&[u8]|->Result<(),String>{
            use std::io::Write;
            fs::OpenOptions::new().create_new(true).write(true).open(p).and_then(|mut f|f.write_all(b)).map_err(|e|e.to_string())
        };
        create(&dir.join("mundo.dvxl"),&bytes)?;
        create(&dir.join("meta.cfg"),b"# QA Rebolo\nname=QA Rebolo\nseed=93031\nmode=survival\n")?;
        create(&dir.join("qa-grindstone-world.txt"),b"TECHCRAFT QA GRINDSTONE ROOM 1\nseed=93031\n")?;
        create(&dir.join("LEIA-TESTE.txt"),b"Rebolo: clique direito. Picaretas (slots 1 e 2) recuperam 82 de durabilidade, nome Primeiro, removem encantamentos e liberam XP. Livro slot 3 vira livro comum e libera XP. Varas slots 4 e 5 viram 53 de durabilidade sem XP. Feche com livro pendente slot 6; confira retorno. Salve, reabra.\n")?;
        create(&root.join("qa-grindstone-root.txt"),b"TECHCRAFT QA GRINDSTONE ROOT 1\n")?;
        Ok(())
    })();
    if result.is_err(){let _=fs::remove_dir_all(root);}
    result
}

#[cfg(feature="qa-grindstone-runtime")]
pub fn grindstone_process_probe()->Result<(),String>{
    use crate::item::{ITEM_BOOK,ITEM_STONE};
    use std::fs;
    let root=crate::launch_root::authenticated_grindstone_root().ok_or("Grindstone exact T required")?;
    let marker=root.join("qa-grindstone-process-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.is_file()&&!m.file_type().is_symlink())
        ||fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT GRINDSTONE DISPOSABLE PROCESS PROOF 1\n"){
        return Err("Dedicated disposable process proof marker required".into());
    }
    let path=root.join("mundos/qa-rebolo/mundo.dvxl");
    let bytes=fs::read(&path).map_err(|e|e.to_string())?;
    let original=save::game_from_bytes(&bytes).map_err(|e|format!("{e:?}"))?;
    let mut app=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("grindstone-probe-audio.cfg"))));
    let fixture=room_inventory(&app.items);
    if original.player.as_ref().is_none_or(|p|p.survival.inventory!=fixture.inventory)
        ||!original.world.drop_records().is_empty()||!original.world.orb_records().is_empty(){return Err("Fresh initial fixture required".into());}
    let reopen=|a:&mut App|->Result<(),String>{
        a.refresh_worlds();let entry=a.worlds.iter().find(|e|e.slug=="qa-rebolo").cloned().ok_or("Grindstone room missing")?;
        a.start_loading("Abrir QA Rebolo",PendingAction::Open(entry));for _ in 0..5{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing||!a.grindstone_scope(ROOM_AT){return Err(format!("Room authentication: {}",a.error_message));}Ok(())
    };
    reopen(&mut app)?;
    let tap=|a:&mut App,r:crate::hud::Rect|{a.mouse_ndc=((r.0+r.2)*0.5,(r.1+r.3)*0.5);a.ui_click(false);};
    let open=|a:&mut App|{
        a.survival.inventory.selected=8;a.grabbed=true;
        let d=Vec3::new(8.5,150.5,8.5)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.use_right(true);
        assert!(a.grindstone_qa_open());assert!(!a.grindstone_qa_vertices().is_empty());
    };
    let input=|a:&mut App,i:usize,to:usize|{
        let l=a.grindstone_qa_layout();tap(a,l.inventory[i]);tap(a,l.inputs[to]);assert!(a.cursor_stack.is_none());
    };
    let xp=|a:&App|a.orbs.iter().map(|o|o.amount).sum::<u32>();
    open(&mut app);input(&mut app,0,0);input(&mut app,1,1);
    let l=app.grindstone_qa_layout();
    let p=app.grindstone_qa.as_ref().unwrap().station.preview(&app.items).unwrap();
    assert_eq!(p.output.durability,Some(82));assert_eq!(p.output.name,fixture.inventory.slots[0].unwrap().name);assert!(p.output.enchants.is_empty());
    let frozen=app.grindstone_qa.as_ref().unwrap().station;
    tap(&mut app,l.inventory[6]);tap(&mut app,l.output);assert_eq!(app.grindstone_qa.as_ref().unwrap().station,frozen);assert_eq!(xp(&app),0);
    tap(&mut app,l.inventory[6]);assert!(app.cursor_stack.is_none());
    let inv=app.survival.inventory.clone();let full_stack=ItemStack::new(&app.items,ITEM_STONE,64);
    for s in &mut app.survival.inventory.slots{if s.is_none(){*s=Some(full_stack);}}
    app.keys.insert(KeyCode::ShiftLeft);tap(&mut app,l.output);app.keys.clear();
    assert_eq!(app.grindstone_qa.as_ref().unwrap().station,frozen);assert_eq!(xp(&app),0);
    app.survival.inventory=inv;app.keys.insert(KeyCode::ShiftLeft);tap(&mut app,l.output);app.keys.clear();
    let repair_xp=xp(&app);assert!((23..=45).contains(&repair_xp));assert!(app.survival.inventory.slots.contains(&Some(p.output)));
    tap(&mut app,l.output);assert_eq!(xp(&app),repair_xp);assert!(app.close_ui_key(KeyCode::Escape));
    open(&mut app);input(&mut app,2,1);let l=app.grindstone_qa_layout();tap(&mut app,l.output);
    assert_eq!(app.cursor_stack.unwrap().item,ITEM_BOOK);assert_eq!(app.cursor_stack.unwrap().name,fixture.inventory.slots[2].unwrap().name);
    tap(&mut app,l.inventory[2]);let book_xp=xp(&app)-repair_xp;assert!((8..=15).contains(&book_xp));assert!(app.close_ui_key(KeyCode::Escape));
    open(&mut app);input(&mut app,3,0);input(&mut app,4,1);let l=app.grindstone_qa_layout();tap(&mut app,l.output);
    assert_eq!(app.cursor_stack.unwrap().durability,Some(53));tap(&mut app,l.inventory[3]);assert_eq!(xp(&app),repair_xp+book_xp);
    assert!(app.close_ui_key(KeyCode::Escape));
    open(&mut app);input(&mut app,5,0);let pending=fixture.inventory.slots[5].unwrap();
    for s in &mut app.survival.inventory.slots{if s.is_none(){*s=Some(full_stack);}}
    let inv=app.survival.inventory.clone();let total=xp(&app);assert_eq!(app.survival.experience.total,0);
    app.save_and_title();assert_eq!(app.screen,ShellScreen::Title,"{}",app.error_message);reopen(&mut app)?;
    assert_eq!(app.survival.inventory,inv);assert_eq!(xp(&app),total);assert_eq!(app.drops.iter().filter(|d|d.stack==pending).count(),1);
    assert!(!app.grindstone_qa_open());assert!(app.save_game());
    let native=save::game_from_bytes(&fs::read(&path).map_err(|e|e.to_string())?).map_err(|e|format!("{e:?}"))?;
    assert_eq!(native.world.orb_records().iter().map(|o|o.amount).sum::<u32>(),total);
    assert_eq!(native.world.drop_records().iter().filter(|d|d.stack==pending).count(),1);
    assert_eq!(native.player.unwrap().survival.inventory,inv);
    println!("GRINDSTONE_RUNTIME_PROCESS_OK opens=4 repair_remaining=82 rod_remaining=53 book=1 repair_xp={repair_xp} book_xp={book_xp} native_reopen=1 pending_drop=1 repeated_save=1 full_shift_refused=1 occupied_refused=1 duplicate_refused=1");
    Ok(())
}

#[cfg(all(test,feature="qa-mending-native-grindstone"))]
#[test]
fn mending_grindstone_actual_app_save_reopen_and_xp(){
    use crate::{block::GRINDSTONE,extended_enchant::{ExtendedEnchantments,ExtendedKind},item::{ITEM_ENCHANTED_BOOK,ITEM_BOOK,ITEM_DIAMOND_PICKAXE}};
    struct Temp(std::path::PathBuf);impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let temp=Temp(std::env::temp_dir().join(format!("tc-native-mending-grindstone-{}",std::process::id())));
    let entry=crate::shell::create_world_entry(&temp.0,"Mending grindstone",73,GameMode::Survival.name()).unwrap();
    let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(73);a.base_seed=73;a.inactive.clear();a.current_world=Some(entry.clone());a.eco=None;
    let p=Vec3::new(8.5,150.,11.5);a.spawn=p;a.world_spawn=p;a.player=Player::new(p);a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;a.survival=SurvivalState::new();
    a.survival.mode=GameMode::Survival;a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for x in 5..12{for z in 6..14{a.world.set_block_quiet(IVec3::new(x,149,z),STONE);}}
    let at=IVec3::new(8,150,8);a.world.set_block_quiet(at,GRINDSTONE);
    let mut ext=ExtendedEnchantments::EMPTY;ext.set(ExtendedKind::Mending,1);
    let mut book=ItemStack::new(&a.items,ITEM_ENCHANTED_BOOK,1);book.enchants.set_extended_fixture(ext);
    let mut pick=ItemStack::new(&a.items,ITEM_DIAMOND_PICKAXE,1);pick.enchants.set_extended_fixture(ext);pick.durability=Some(200);
    a.survival.inventory.slots[0]=Some(book);a.survival.inventory.slots[1]=Some(pick);
    assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(a.survival.inventory.slots[0],Some(book));assert_eq!(a.survival.inventory.slots[1],Some(pick));a.screen=ShellScreen::Playing;a.eco=None;a.player=Player::new(p);a.grindstone_trial=true;
    let direction=Vec3::new(8.5,150.5,8.5)-a.player.eye();a.player.yaw=(-direction.x).atan2(-direction.z);a.player.pitch=direction.y.atan2(direction.x.hypot(direction.z));
    a.survival.inventory.selected=8;a.grabbed=true;a.use_right(true);assert!(a.grindstone_qa_open());
    let l=a.grindstone_qa_layout();let tap=|a:&mut App,r:crate::hud::Rect|{a.mouse_ndc=((r.0+r.2)*0.5,(r.1+r.3)*0.5);a.ui_click(false);};
    tap(&mut a,l.inventory[0]);tap(&mut a,l.inputs[0]);assert!(a.cursor_stack.is_none());assert_eq!(a.grindstone_qa.as_ref().unwrap().station.inputs[0],Some(book));
    assert_eq!(a.grindstone_qa.as_ref().unwrap().station.preview(&a.items).unwrap().xp_bounds(),(13,25));
    tap(&mut a,l.output);assert_eq!(a.cursor_stack.unwrap().item,ITEM_BOOK);assert!(a.cursor_stack.unwrap().enchants.is_empty());
    let xp=a.orbs.iter().map(|o|o.amount).sum::<u32>();assert!((13..=25).contains(&xp));
    tap(&mut a,l.output);assert_eq!(a.orbs.iter().map(|o|o.amount).sum::<u32>(),xp);tap(&mut a,l.inventory[0]);
    tap(&mut a,l.inventory[1]);tap(&mut a,l.inputs[1]);assert!(a.cursor_stack.is_none());
    tap(&mut a,l.output);let plain=a.cursor_stack.unwrap();assert_eq!(plain.durability,Some(200));assert!(plain.enchants.is_empty());tap(&mut a,l.inventory[1]);
    let total=a.orbs.iter().map(|o|o.amount).sum::<u32>();assert!((13..=25).contains(&(total-xp)));a.close_ui();
    assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(a.survival.inventory.slots[0].unwrap().item,ITEM_BOOK);assert_eq!(a.survival.inventory.slots[1],Some(plain));assert_eq!(a.orbs.iter().map(|o|o.amount).sum::<u32>(),total);
    println!("MENDING_GRINDSTONE_ACTUAL_APP_OK typed_book=1 typed_pick=1 xp_orbs=1 duplicate_refused=1 native_reopens=2 wear=200");
}
