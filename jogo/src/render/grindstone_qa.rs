//! Actual App/station UI proof only in a disposable test build. No
//! ordinary runtime registration or persistent station inventories.
use super::*;
impl App {
    pub(super) fn grindstone_qa_open(&self)->bool{
        #[cfg(all(test,feature="qa-grindstone-app"))]{return self.ui_open&&self.grindstone_qa.is_some();}
        #[cfg(not(all(test,feature="qa-grindstone-app")))]{false}
    }
    pub(super) fn grindstone_qa_vertices(&self)->Vec<HudVertex>{
        #[cfg(all(test,feature="qa-grindstone-app"))]{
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
#[cfg(all(test,feature="qa-grindstone-app"))]
pub(super) struct Session{pub at:IVec3,pub station:crate::grindstone::Station}
#[cfg(all(test,feature="qa-grindstone-app"))]
impl App{
    pub(super) fn open_grindstone_qa(&mut self,at:IVec3){
        if !self.grindstone_trial||self.world.get_block(at)!=crate::block::GRINDSTONE{return;}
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
        if self.world.get_block(s.at)!=crate::block::GRINDSTONE{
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
    app.screen=ShellScreen::Playing;app.grabbed=true;app.grindstone_trial=true;
    crate::shell::write_world_meta(&entry).unwrap();
    let aim=|a:&mut App|{
        let d=Vec3::new(AT.x as f32+0.5,AT.y as f32+0.5,AT.z as f32+0.5)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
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
