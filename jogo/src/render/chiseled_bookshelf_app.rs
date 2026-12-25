//! Actual App right-use + native save + real comparator scheduling, but
//! test-only. Missing exact local Java model prevents visible activation.
use super::*;
use crate::{chiseled_bookshelf_app_carrier as qa,item::{ITEM_BOOK,ITEM_ENCHANTED_BOOK}};
impl App{
    pub(super) fn shelf_use(&mut self,initial:bool){
        if !initial||self.survival.mode!=GameMode::Survival||sneak_pressed(self.mod_keys())
            ||!self.current_world.as_ref().is_some_and(|e|self.shelf_test_root.as_ref().is_some_and(|r|qa::matches(r,&e.save_path))){return;}
        let Some(state)=self.world.qa_shelf.as_ref()else{return;};
        // Only centers of North-front cells are certified by this fixture;
        // arbitrary boundary clicks, orientations and full-inventory drop
        // behavior remain disabled until the exact source is available.
        if state.facing!=0||!state.valid_cell(&self.world){return;}
        let eye=self.player.eye();let dir=self.player.look_dir();
        let Some(hit)=raycast(&self.world,eye,dir,4.5)else{return;};
        #[cfg(feature="qa-chiseled-bookshelf-runtime")]
        if crate::chiseled_bookshelf_runtime::craft_enabled()&&hit.block==crate::chiseled_bookshelf_runtime::TABLE&&hit.id==crate::block::CRAFTING_TABLE{self.open_ui(3,3);return;}
        if hit.block!=qa::POS||hit.id!=state.id()||hit.normal!=IVec3::new(0,0,-1){return;}
        let p=eye+dir*hit.distance;
        let x=1.0-(p.x-qa::POS.x as f32);let y=p.y-qa::POS.y as f32;
        let Some(col)=(0..3).find(|&i|(x-(i as f32+0.5)/3.).abs()<0.12)else{return;};
        let row=if (y-0.75).abs()<0.13{0}else if (y-0.25).abs()<0.13{1}else{return;};
        let index=row*3+col;
        let mut next=state.clone();
        let selected=self.survival.inventory.selected;
        let mut source=self.survival.inventory.held();
        if let Some(existing)=next.shelf.slots()[index]{
            if self.survival.inventory.room_for(&existing,&self.items)<1{return;}
            let mut dst=None;
            if !next.shelf.remove(index,&mut dst){return;}
            assert!(self.survival.inventory.add(dst.unwrap(),&self.items).is_none());
        }else{
            if !source.is_some_and(|s|matches!(s.item,ITEM_BOOK|ITEM_ENCHANTED_BOOK)){return;}
            if !next.shelf.insert(index,&mut source,&self.items){return;}
            self.survival.inventory.slots[selected]=source;
        }
        let id=next.id();
        self.world.set_block_quiet(qa::POS,id);
        self.world.qa_shelf=Some(next);
        self.redstone.notify_furnace_inventory(&self.world,qa::POS);
        self.queue_affected(qa::POS);
    }
}
#[test]
fn chiseled_bookshelf_app_signed_click_save_comparator(){
    use crate::{chiseled_bookshelf::Shelf,item::ItemName,enchant::{EnchantSet,Enchantment},block::{AIR,comparator_block,comparator_state},save::PlayerSave};
    let root=std::env::temp_dir().join(format!("tc-csq1-app-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Clean(root.clone());let path=qa::sign(&root);
    let mut world=World::new(qa::SEED);let at=qa::POS;let cmp=at+IVec3::new(1,0,0);
    for x in 5..=11{for z in 4..=11{for y in 149..=154{world.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
    let empty=qa::State{facing:0,shelf:Shelf::default()};world.set_block_quiet(at,empty.id());world.set_block_quiet(cmp,comparator_block(2,false,0));
    let items=ItemRegistry::new();let mut survival=crate::survival::SurvivalState::new();
    let book=ItemStack{name:ItemName::new("livro QA"),..ItemStack::new(&items,ITEM_BOOK,5)};
    let mut enchants=EnchantSet::new();enchants.set(Enchantment::Sharpness,3);
    let magic=ItemStack{name:ItemName::new("encanto QA"),enchants,..ItemStack::new(&items,ITEM_ENCHANTED_BOOK,1)};
    survival.inventory.slots[0]=Some(book);survival.inventory.slots[1]=Some(magic);
    let spawn=Vec3::new(8.5,150.,5.5);
    let player=PlayerSave::new(spawn,0.,0.,spawn,survival);
    let bytes=save::game_to_bytes(&world,Some(&player),&Default::default());
    assert!(save::game_from_bytes(&bytes).is_err());
    qa::persist(&root,&path,&bytes,&empty,&items).unwrap();
    let first=std::fs::read(&path).unwrap();assert!(save::game_from_bytes(&first).is_err());
    let entry=crate::shell::WorldEntry{name:"QA Estante".into(),slug:"qa-estante".into(),dir:path.parent().unwrap().to_owned(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{
        let mut a=App::build(AudioEngine::silent_for_test);a.shelf_test_root=Some(root.clone());a.current_world=Some(entry.clone());
        a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;a
    };
    let click=|a:&mut App,i:usize,initial:bool|{
        a.player.pos=spawn;
        let x=at.x as f32+1.-(i%3) as f32/3.-1./6.;
        let y=at.y as f32+if i<3{0.75}else{0.25};
        let p=Vec3::new(x,y,at.z as f32);
        let d=p-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        a.use_right(initial);
    };
    let settle=|a:&mut App,expected:u8|{
        for _ in 0..8{a.redstone.tick_for_containers(&mut a.world,0.05,&a.furnaces,&a.chests,&a.items);}
        assert_eq!(comparator_state(a.world.get_block(cmp)).unwrap().output,expected);
    };
    let mut a=open();
    for i in [5,2,0,4,1]{click(&mut a,i,true);assert!(a.world.qa_shelf.as_ref().unwrap().shelf.slots()[i].is_some());settle(&mut a,i as u8+1);}
    assert!(a.survival.inventory.slots[0].is_none());
    a.survival.inventory.set_selected(1);click(&mut a,3,true);settle(&mut a,4);
    assert!(a.survival.inventory.slots[1].is_none());
    assert_eq!(a.world.qa_shelf.as_ref().unwrap().shelf.slots()[3],Some(magic));
    let all=a.world.qa_shelf.clone();click(&mut a,3,false);assert_eq!(a.world.qa_shelf,all);
    assert!(a.save_game());let full=std::fs::read(&path).unwrap();assert!(save::game_from_bytes(&full).is_err());assert_ne!(full,first);
    let mut b=open();assert_eq!(b.world.qa_shelf,all);assert_eq!(comparator_state(b.world.get_block(cmp)).unwrap().output,4);
    for i in [3,4,2,1,0,5]{click(&mut b,i,true);settle(&mut b,i as u8+1);}
    assert!(b.world.qa_shelf.as_ref().unwrap().shelf.slots().iter().all(Option::is_none));
    assert_eq!(b.world.qa_shelf.as_ref().unwrap().shelf.comparator_after_interaction(),Some(6));
    let books=b.survival.inventory.slots.iter().flatten().filter(|s|s.item==ITEM_BOOK).map(|s|s.count as u32).sum::<u32>();assert_eq!(books,5);
    assert!(b.survival.inventory.slots.iter().flatten().any(|s|*s==magic));
    assert!(b.save_game());let c=open();assert_eq!(c.world.qa_shelf,b.world.qa_shelf);assert_eq!(comparator_state(c.world.get_block(cmp)).unwrap().output,6);
    let before=std::fs::read(&path).unwrap();
    std::fs::remove_file(root.join("qa-estante-root.txt")).unwrap();
    assert!(qa::open(&root,&path,&items).is_err());assert!(!b.save_game());assert_eq!(std::fs::read(&path).unwrap(),before);
    println!("CHISELED_SHELF_SIGNED_APP_OK insert=6 remove=6 comparator=1..6 reopens=2 exact_enchanted=1 empty_last=6 ordinary_raw_refused=1 ordinary_envelope_refused=1 missing_signature_refused=1 no_duplicate=1 visual=unavailable");
}

/// Real executable path validation, only with a disposable process-copy
/// marker. Uses the actual startup catalog, registry and atlas, not a test
/// injected global runtime. Never runs on the user's initial room.
#[cfg(feature="qa-chiseled-bookshelf-runtime")]
pub fn shelf_runtime_process_probe()->Result<(),String>{
    use crate::{block::{comparator_state,BlockRegistry},chiseled_bookshelf_runtime as runtime,
        chiseled_bookshelf_catalog_qa::{FIRST,LAST},texture,texpack,vanilla_data};
    let root=runtime::root().ok_or("explicit signed shelf L capability required")?;
    let marker=root.join("qa-shelf-process-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.is_file()&&!m.file_type().is_symlink())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT SHELF DISPOSABLE PROCESS PROOF 1\n"){return Err("disposable proof marker required".into());}
    let path=root.join("mundos/qa-estante/mundo.dvxl");
    let raw=std::fs::read(&path).map_err(|e|e.to_string())?;
    if save::game_from_bytes(&raw).is_ok(){return Err("ordinary reader accepted CSQ1".into());}
    let items=ItemRegistry::new();let g=qa::open(root,&path,&items)?;
    if g.world.qa_shelf.as_ref().is_none_or(|s|s.shelf.slots().iter().any(Option::is_some))||
        !g.player.as_ref().is_some_and(|p|p.survival.inventory.count_item(ITEM_BOOK)==5&&p.survival.inventory.count_item(ITEM_ENCHANTED_BOOK)==1){return Err("fresh initial disposable fixture required".into());}
    runtime::check_runtime()?;
    let n=runtime::extra_layers();let minimum=crate::viewmodel::required_atlas_layers();let base=texture::atlas_layers()-n;let stride=(texture::TILE_SIZE*texture::TILE_SIZE*4) as usize;
    let mut atlas=texture::generate_atlas();assert_eq!(atlas.len(),texture::atlas_layers() as usize*stride);
    let tail=atlas[base as usize*stride..].to_vec();let _=texpack::apply_to_atlas(&mut atlas);assert_eq!(&atlas[base as usize*stride..],&tail);
    let blocks=BlockRegistry::new();let models=&vanilla_data::global().ok_or("missing local data")?.models;
    for raw in FIRST..=LAST {let id=BlockId(raw);let d=blocks.get(id);assert!(d.solid&&!d.breakable);
        assert!(models.quads(id).is_some_and(|q|!q.is_empty()&&q.iter().all(|q|(base..base+n).contains(&u32::from(q.tile)))));}
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("shelf-proof-audio.cfg"))));
    let reopen=|a:&mut App|->Result<(),String>{
        a.refresh_worlds();let entry=a.worlds.iter().find(|e|e.slug=="qa-estante").cloned().ok_or("room missing")?;
        a.start_loading("Abrir Estante QA",PendingAction::Open(entry));for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing||a.world.qa_shelf.is_none(){return Err(format!("open failed: {}",a.error_message));}
        a.eco=None;a.grabbed=true;Ok(())
    };
    reopen(&mut a)?;
    // Actual signed room, table right-click and inventory clicks; no direct
    // generation of the shelf item or mutation of the crafting grid.
    use crate::item::{ITEM_PLANKS,ITEM_WOOD_SLAB,ITEM_STONE_SLAB};
    assert!(runtime::craft_enabled());
    let recipe=a.recipes.iter().find(|r|r.output==runtime::ITEM).expect("native shelf recipe");
    let data=vanilla_data::global().unwrap();
    assert_eq!(data.local_recipe_keys(recipe),["minecraft:chiseled_bookshelf"]);
    assert_eq!(data.local_recipe_category(recipe),Some(crate::vanilla_data::RecipeBookCategory::Redstone));
    // Unlock is granted by fixture's actual local advancement upon observing
    // the staging inventory. No hand-minted unlock or category fallback.
    assert!(a.recipe_discovery.archived().known.contains("minecraft:chiseled_bookshelf"));
    assert!(runtime::ingredient(Some(ITEM_PLANKS),Some(ITEM_PLANKS)));
    assert!(!runtime::ingredient(Some(ITEM_WOOD_SLAB),Some(ITEM_STONE_SLAB)));
    a.player.pos=Vec3::new(8.5,150.,5.5);
    let d=Vec3::new(6.5,150.5,6.5)-a.player.eye();
    a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.use_right(true);
    assert_eq!((a.craft_grid.width,a.craft_grid.height),(3,3));
    let layout=inventory_layout(16./9.,3,3);
    let press=|a:&mut App,rect:(f32,f32,f32,f32),right:bool|{a.mouse_ndc=((rect.0+rect.2)/2.,(rect.1+rect.3)/2.);a.ui_click(right);};
    press(&mut a,layout.inventory[2],false);
    for i in [0,1,2,6,7,8]{press(&mut a,layout.craft[i],true);}
    assert!(a.cursor_stack.is_none());
    press(&mut a,layout.inventory[3],false);
    for i in [3,4,5]{press(&mut a,layout.craft[i],true);}
    assert!(a.cursor_stack.is_none());
    assert_eq!(a.craft_grid.preview(&a.recipes,&a.items).map(|s|(s.item,s.count)),Some((runtime::ITEM,1)));
    assert_eq!(a.craft_grid.cells.iter().flatten().map(|s|u32::from(s.count)).sum::<u32>(),9);
    assert_eq!(a.survival.inventory.count_item(runtime::ITEM),0);
    press(&mut a,layout.output,false);
    assert!(a.craft_grid.cells.iter().all(Option::is_none));
    assert_eq!(a.cursor_stack.map(|s|(s.item,s.count)),Some((runtime::ITEM,1)));
    press(&mut a,layout.inventory[4],false);a.close_ui();
    assert_eq!(a.survival.inventory.count_item(runtime::ITEM),1);
    assert_eq!(a.survival.inventory.count_item(ITEM_PLANKS),0);
    assert_eq!(a.survival.inventory.count_item(ITEM_WOOD_SLAB),0);
    let def=a.items.get(runtime::ITEM).unwrap();let item=runtime::item_quads().expect("exact local item model");
    assert_eq!(item.len(),11);let mut drop_art=Vec::new();
    push_dropped_item_bounded(&mut drop_art,Some(def),&a.world.registry,Some(models),Vec3::new(0.,0.,0.),0.,[1.,1.],texture::atlas_layers());
    let tile_witness:Vec<_>=item.iter().flat_map(|q|[u32::from(q.tile);6]).collect();
    assert_eq!(drop_art.iter().map(|v|v.tile).collect::<Vec<_>>(),tile_witness);
    let mut reject_art=Vec::new();push_dropped_item_bounded(&mut reject_art,Some(def),&a.world.registry,Some(models),Vec3::new(0.,0.,0.),0.,[1.,1.],base);assert!(reject_art.is_empty());
    let stack=a.survival.inventory.slots[4].unwrap();let mut off=Vec::new();a.push_secondary_viewmodel(&mut off,stack,[1.,1.]);
    assert_eq!(off.iter().map(|v|v.tile).collect::<Vec<_>>(),tile_witness);
    a.survival.inventory.set_selected(4);let (main,_)=a.viewmodel_vertices(16./9.,0.);
    assert_eq!(main.iter().filter(|v|(base..base+n).contains(&v.tile)).map(|v|v.tile).collect::<Vec<_>>(),tile_witness);
    assert!(crate::hud::shelf_exact_hud_probe(a.slot_view(Some(stack))));
    println!("SHELF_EXACT_LOCAL_ITEM_RENDER_OK quads=11 drop=66 main=66 off=66 hotbar=1 inventory=1 creative_icon=1 additional_atlas_layers=0 synthetic_only=1");
    // Scope explicitly remains incapable of general placement; an attempt
    // at a free floor cell must not consume the crafted item or add a state.
    let old=a.world.qa_shelf.clone();a.survival.inventory.set_selected(4);
    let p=Vec3::new(9.5,150.,6.5);let d=p-a.player.eye();
    a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.use_right(true);
    assert_eq!(a.world.qa_shelf,old);assert_eq!(a.survival.inventory.count_item(runtime::ITEM),1);
    assert!(a.save_game(),"{}",a.error_message);reopen(&mut a)?;
    assert_eq!(a.survival.inventory.count_item(runtime::ITEM),1);
    assert!(a.recipe_discovery.archived().known.contains("minecraft:chiseled_bookshelf"));
    println!("SHELF_LOCAL_RECIPE_DISCOVERY_OK local_key=1 local_category=1 local_advancement=1 native_reopen=1 synthetic_only=1");
    a.survival.inventory.set_selected(0);
    println!("SHELF_CRAFT_NATIVE_APP_OK table_use=1 local_tags=1 wrong_slab_refused=1 preview_no_debit=1 ingredients=9 output=1 native_reopen=1 placement_refused=1");
    let cmp=qa::POS+IVec3::new(1,0,0);
    let click=|a:&mut App,i:usize|{
        a.player.pos=Vec3::new(8.5,150.,5.5);
        let p=Vec3::new(qa::POS.x as f32+1.-(i%3) as f32/3.-1./6.,qa::POS.y as f32+if i<3{0.75}else{0.25},qa::POS.z as f32);
        let d=p-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.use_right(true);
        for _ in 0..8{a.redstone.tick_for_containers(&mut a.world,0.05,&a.furnaces,&a.chests,&a.items);}
        assert_eq!(comparator_state(a.world.get_block(cmp)).unwrap().output,i as u8+1);
    };
    for i in [5,2,0,4,1]{click(&mut a,i);assert!(a.world.qa_shelf.as_ref().unwrap().shelf.slots()[i].is_some());}
    a.survival.inventory.set_selected(1);click(&mut a,3);
    let full=a.world.qa_shelf.clone();assert!(full.as_ref().unwrap().shelf.slots().iter().all(Option::is_some));
    assert!(a.save_game(), "{}",a.error_message);reopen(&mut a)?;assert_eq!(a.world.qa_shelf,full);
    for i in [3,4,2,1,0,5]{click(&mut a,i);}
    let empty=a.world.qa_shelf.clone();assert!(empty.as_ref().unwrap().shelf.slots().iter().all(Option::is_none));
    assert_eq!(a.survival.inventory.count_item(ITEM_BOOK),5);assert_eq!(a.survival.inventory.count_item(ITEM_ENCHANTED_BOOK),1);
    assert!(a.save_game(), "{}",a.error_message);reopen(&mut a)?;assert_eq!(a.world.qa_shelf,empty);
    assert_eq!(comparator_state(a.world.get_block(cmp)).unwrap().output,6);
    assert_eq!(a.survival.inventory.count_item(runtime::ITEM),1);
    // Loose item carrier, independent of breaking a placed shelf. Actual Q,
    // native save while item is on floor, gameplay pickup, second reopen.
    let slot=a.survival.inventory.slots[..crate::item::HOTBAR_SLOTS].iter().position(|s|s.is_some_and(|s|s.item==runtime::ITEM)).ok_or("crafted hotbar item missing")?;
    a.survival.inventory.set_selected(slot);a.drop_key();
    assert_eq!(a.survival.inventory.count_item(runtime::ITEM),0);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==runtime::ITEM).count(),1);
    assert!(a.save_game(),"{}",a.error_message);reopen(&mut a)?;
    assert_eq!(a.survival.inventory.count_item(runtime::ITEM),0);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==runtime::ITEM&&d.stack.count==1).count(),1);
    for _ in 0..80{
        let Some(d)=a.drops.iter().find(|d|d.stack.item==runtime::ITEM)else{break;};
        a.player.pos=d.pos-Vec3::new(0.,0.9,0.);
        crate::drops::update_drops(&mut a.drops,&a.world,a.player.pos,&mut a.survival.inventory,&a.items,0.05);
    }
    assert_eq!(a.survival.inventory.count_item(runtime::ITEM),1);
    assert!(!a.drops.iter().any(|d|d.stack.item==runtime::ITEM));
    assert!(a.save_game(),"{}",a.error_message);reopen(&mut a)?;
    assert_eq!(a.survival.inventory.count_item(runtime::ITEM),1);
    assert!(!a.drops.iter().any(|d|d.stack.item==runtime::ITEM));
    println!("SHELF_LOOSE_ITEM_NATIVE_OK q=1 drop_reopen=1 pickup=1 inventory_reopen=1 duplicate=0");
    let ordinary=root.join("mundos/qa-camara-da-patina/mundo.dvxl");assert!(a.load_save_from(&ordinary).is_err());
    println!("SHELF_RUNTIME_PROCESS_OK models=256 reserved_registry=256 actual_local_layers={n} base_layers={base} minimum_with_shelf={minimum} tail_preserved=1 inserts=6 removes=6 reopens=2 comparator=6 ordinary_world_refused=1 gpu_screen=0");
    Ok(())
}

#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
impl App{
    pub(super) fn shelf_multi_use(&mut self,initial:bool){
        use crate::chiseled_bookshelf_app_carrier::multi_qa as multi;
        if !initial||self.survival.mode!=GameMode::Survival||sneak_pressed(self.mod_keys())||!crate::chiseled_bookshelf_runtime::multi_app_active()
            ||!self.current_world.as_ref().is_some_and(|e|self.shelf_test_root.as_ref().is_some_and(|r|multi::multi_app_matches(r,&e.save_path))){return;}
        let eye=self.player.eye();let dir=self.player.look_dir();let Some(hit)=raycast(&self.world,eye,dir,4.5)else{return;};
        if hit.block==multi::APP_TABLE&&hit.id==crate::block::CRAFTING_TABLE&&crate::chiseled_bookshelf_runtime::craft_enabled(){self.open_ui(3,3);return;}
        let Some(state)=self.world.qa_shelves_multi.as_ref().and_then(|m|m.get(hit.block)).cloned()else{
            // Scope note: designated floor-top cells only. Real ray, actual
            // selected inventory and ordinary unit-block collision admission.
            // Other replaceables/side supports are not silently enabled.
            if !self.held_stack().is_some_and(|s|s.item==crate::chiseled_bookshelf_runtime::ITEM){return;}
            let p=hit.place_pos();if !multi::APP_PLACE_POINTS.contains(&p)||hit.normal!=IVec3::new(0,1,0)||hit.id!=STONE||self.world.get_block(p)!=crate::block::AIR{return;}
            let bounds=Aabb::block(p);if self.player.aabb().intersects(bounds)||self.mobs.iter().any(|m|m.aabb().intersects(bounds)){return;}
            let Some(facing)=multi::techcraft_horizontal(self.player.yaw)else{return;};
            let mut m=self.world.qa_shelves_multi.take().expect("multi shelf map");let placed=multi::place_admitted_app(&mut m,&mut self.world,p,facing,&mut self.survival,&self.items);self.world.qa_shelves_multi=Some(m);
            if placed{self.world.relight_positions(&affected_chunks(p));self.queue_affected(p);self.redstone.notify(p);self.fluids.notify(p);}
            return;
        };if state.id()!=hit.id{return;}
        let point=eye+dir*hit.distance;let local=point-Vec3::new(hit.block.x as f32,hit.block.y as f32,hit.block.z as f32);
        let Some(index)=multi::slot_at_hit(state.facing,hit.normal,local)else{return;};
        let mut staged=self.survival.inventory.clone();let selected=staged.selected;
        let (mut source,insert)=if let Some(existing)=state.shelf.slots()[index]{
            if staged.add(existing,&self.items).is_some(){return;}(None,false)
        }else{
            let held=staged.held();if !held.is_some_and(|s|matches!(s.item,ITEM_BOOK|ITEM_ENCHANTED_BOOK)){return;}(held,true)
        };
        let mut m=self.world.qa_shelves_multi.take().expect("validated multi shelf map");
        let changed=m.edit(&mut self.world,hit.block,index,&mut source,&self.items,insert);
        self.world.qa_shelves_multi=Some(m);if !changed{return;}
        if insert{staged.slots[selected]=source;}else{debug_assert_eq!(source,state.shelf.slots()[index]);}
        self.survival.inventory=staged;self.redstone.notify_furnace_inventory(&self.world,hit.block);self.queue_affected(hit.block);
    }
}

#[cfg(feature="qa-chiseled-bookshelf-multi-mining")]
impl App{
    fn shelf_mining_reset(&mut self){self.breaking.reset();self.shelf_mining.reset();}
    pub(super) fn shelf_multi_break_tick(&mut self,dt:f32){
        use crate::chiseled_bookshelf_app_carrier::multi_qa as multi;
        if !self.mouse_left||!self.grabbed||self.ui_open||!dt.is_finite()||!(0.0..=0.25).contains(&dt)||self.survival.mode!=GameMode::Survival
            ||!self.player.on_ground||self.player.in_water||self.player.head_in_water||self.player.in_lava||self.player.flying||self.player.gliding
            ||!self.survival.effects.is_empty()||!crate::chiseled_bookshelf_runtime::multi_app_active()
            ||!self.current_world.as_ref().is_some_and(|e|self.shelf_test_root.as_ref().is_some_and(|r|multi::multi_app_matches(r,&e.save_path))){
            self.shelf_mining_reset();return;
        }
        let Some(hit)=raycast(&self.world,self.player.eye(),self.player.look_dir(),4.5)else{self.shelf_mining_reset();return;};
        let p=hit.block;
        if !multi::APP_PLACE_POINTS.contains(&p)||!self.world.qa_shelves_multi.as_ref().and_then(|m|m.get(p)).is_some_and(|s|s.id()==hit.id){self.shelf_mining_reset();return;}
        let tool=self.held_stack();
        let Some(speed)=multi::mining_speed(tool,&self.items)else{self.shelf_mining_reset();return;};
        if self.breaking.target!=Some(p)||self.breaking.block!=hit.id{self.shelf_mining.reset();}
        let prog=self.shelf_mining.advance(p,hit.id,self.survival.inventory.selected,tool,speed,dt);
        self.breaking.target=Some(p);self.breaking.block=hit.id;self.breaking.progress=prog.min(1.);
        if prog<1.{return;}
        let mut m=self.world.qa_shelves_multi.take().expect("multi map");
        let result=multi::break_app_admitted(&mut m,&mut self.world,p,&mut self.survival,&mut self.drops,&self.items);
        self.world.qa_shelves_multi=Some(m);self.shelf_mining_reset();
        if let Some(content)=result{
            self.world.relight_positions(&affected_chunks(p));self.queue_affected(p);self.redstone.notify(p);
            if content{self.redstone.notify_furnace_inventory(&self.world,p);}
            self.fluids.notify(p);
        }
    }
}

/// Actual App ray/use + signed CSQ2 world loader/writer. Only executed by
/// explicit disposable proof marker in authenticated multi L package copy.
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub fn shelf_multi_app_process_probe()->Result<(),String>{
    use crate::{chiseled_bookshelf_app_carrier::multi_qa as multi,chiseled_bookshelf_runtime as runtime,block::comparator_state,item::ItemName,enchant::{EnchantSet,Enchantment}};
    let root=runtime::root().ok_or("authenticated L scope required")?;let marker=root.join("qa-shelf-multi-app-proof.txt");
    let real=marker.symlink_metadata().ok().is_some_and(|m|{
        #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
        m.is_file()&&!m.file_type().is_symlink()
    });
    if !runtime::multi_app_active()||!real||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT SHELF MULTI APP DISPOSABLE PROOF 1\n"){return Err("explicit signed disposable multi App marker required".into());}
    let path=root.join("mundos/qa-estante/mundo.dvxl");let raw=std::fs::read(&path).map_err(|e|e.to_string())?;assert!(save::game_from_bytes(&raw).is_err());
    let items=ItemRegistry::new();let initial=multi::open_multi_signed(root,&path,&items)?;
    // Probe only: exact pristine fixture, before App creation or ANY write.
    // An ended mining run can return to four empty shelves and the same
    // total book counts, but noninitial last slots/items must refuse replay.
    if initial.world.qa_shelves_multi.as_ref().is_none_or(|m|m.len()!=4||multi::APP_POINTS.iter().enumerate().any(|(f,&p)|m.get(p).is_none_or(|s|s.facing!=f as u8||s.shelf.last_slot().is_some()||s.shelf.slots().iter().any(Option::is_some))))
        ||!initial.world.drop_records().is_empty(){return Err("fresh multi shelf fixture required".into());}
    if !initial.player.as_ref().is_some_and(|p|p.survival.inventory==multi::initial_app_inventory(&items)&&p.survival.offhand().is_none()&&p.survival.armor.iter().all(Option::is_none)&&p.survival.ender_storage().is_none()){
        return Err("fresh exact inventory required".into());
    }
    runtime::check_runtime()?;
    // Exact source thresholds independent of floating ray rounding. Use
    // binary fractions and near-boundary witnesses on all four fronts.
    let local=|f:u8,u:f32,v:f32|match f{0=>Vec3::new(1.-u,v,0.),1=>Vec3::new(1.,v,1.-u),2=>Vec3::new(u,v,1.),_=>Vec3::new(0.,v,u)};
    for f in 0..4u8{
        let n=multi::front(f).unwrap();
        for (u,c) in [(0.,0),(0.374_999,0),(0.375,1),(0.687_499,1),(0.6875,2),(1.,2)]{
            assert_eq!(multi::slot_at_hit(f,n,local(f,u,0.5)),Some(c));assert_eq!(multi::slot_at_hit(f,n,local(f,u,0.499_999)),Some(3+c));
        }
        for wrong in [IVec3::new(-n.x,0,-n.z),IVec3::new(0,1,0),IVec3::new(0,-1,0)]{assert_eq!(multi::slot_at_hit(f,wrong,local(f,0.5,0.5)),None);}
    }
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("shelf-multi-app-proof-audio.cfg"))));
    let reopen=|a:&mut App|->Result<(),String>{
        a.refresh_worlds();let entry=a.worlds.iter().find(|e|e.slug=="qa-estante").cloned().ok_or("multi room missing")?;
        a.start_loading("Abrir Estante Multi QA",PendingAction::Open(entry));for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing||a.world.qa_shelves_multi.is_none()||a.world.qa_shelf.is_some(){return Err(format!("multi App load failed: {}",a.error_message));}
        a.eco=None;a.grabbed=true;Ok(())
    };
    let aim_at=|a:&mut App,p:IVec3,f:u8,index:usize|{
        let n=multi::front(f).unwrap();
        a.player.pos=Vec3::new(p.x as f32+0.5+2.5*n.x as f32,p.y as f32,p.z as f32+0.5+2.5*n.z as f32);
        let u=[0.1875,0.53125,0.84375][index%3];let v=if index<3{0.75}else{0.25};let q=local(f,u,v);
        let target=Vec3::new(p.x as f32+q.x,p.y as f32+q.y,p.z as f32+q.z);let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        let hit=raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).expect("real multi ray hit");assert_eq!(hit.block,p);assert_eq!(hit.normal,n);
    };
    let aim=|a:&mut App,f:u8,i:usize|aim_at(a,multi::APP_POINTS[f as usize],f,i);
    let settle_at=|a:&mut App,p:IVec3,expected:u8|{for _ in 0..8{a.redstone.tick_for_containers(&mut a.world,0.05,&a.furnaces,&a.chests,&a.items);}assert_eq!(comparator_state(a.world.get_block(p)).unwrap().output,expected);};
    let settle=|a:&mut App,f:u8,expected:u8|settle_at(a,multi::comparator_at(f).0,expected);
    reopen(&mut a)?;let old=a.world.qa_shelves_multi.clone();aim(&mut a,0,0);a.use_right(false);assert_eq!(a.world.qa_shelves_multi,old);
    let mut enchants=EnchantSet::new();enchants.set(Enchantment::Sharpness,3);let magic=ItemStack{name:ItemName::new("encanto QA multi"),enchants,..ItemStack::new(&a.items,ITEM_ENCHANTED_BOOK,1)};
    for f in 0..4u8{
        let p=multi::APP_POINTS[f as usize];a.survival.inventory.set_selected(0);
        for i in [5,2,0,4,1]{aim(&mut a,f,i);a.use_right(true);assert!(a.world.qa_shelves_multi.as_ref().unwrap().get(p).unwrap().shelf.slots()[i].is_some());settle(&mut a,f,i as u8+1);}
        a.survival.inventory.set_selected(f as usize+1);aim(&mut a,f,3);a.use_right(true);settle(&mut a,f,4);
        assert_eq!(a.world.qa_shelves_multi.as_ref().unwrap().get(p).unwrap().shelf.slots()[3],Some(magic));
    }
    assert_eq!(a.survival.inventory.count_item(ITEM_BOOK),0);assert_eq!(a.survival.inventory.count_item(ITEM_ENCHANTED_BOOK),0);
    let full=a.world.qa_shelves_multi.clone();assert!(a.save_game(),"{}",a.error_message);let full_bytes=std::fs::read(&path).unwrap();assert_ne!(full_bytes,raw);assert!(save::game_from_bytes(&full_bytes).is_err());
    reopen(&mut a)?;assert_eq!(a.world.qa_shelves_multi,full);
    // Every comparator stores its own signal, not shared per process.
    for f in 0..4u8{let(p,_)=multi::comparator_at(f);assert_eq!(comparator_state(a.world.get_block(p)).unwrap().output,4);}
    for f in 0..4u8{for i in [3,4,2,1,0,5]{aim(&mut a,f,i);a.use_right(true);settle(&mut a,f,i as u8+1);}}
    let empty=a.world.qa_shelves_multi.clone();for p in multi::APP_POINTS{let s=empty.as_ref().unwrap().get(p).unwrap();assert!(s.shelf.slots().iter().all(Option::is_none));assert_eq!(s.shelf.last_slot(),Some(5));}
    assert_eq!(a.survival.inventory.count_item(ITEM_BOOK),20);assert_eq!(a.survival.inventory.count_item(ITEM_ENCHANTED_BOOK),4);assert_eq!(a.survival.inventory.slots.iter().flatten().filter(|s|**s==magic).count(),4);
    assert!(a.save_game(),"{}",a.error_message);reopen(&mut a)?;assert_eq!(a.world.qa_shelves_multi,empty);
    for f in 0..4u8{let(p,_)=multi::comparator_at(f);assert_eq!(comparator_state(a.world.get_block(p)).unwrap().output,6);}
    // Use exact Java yaw-sector witnesses, then the actual TechCraft camera
    // conversion and floor-ray collision check in the dedicated room.
    for (yaw,cardinal) in [(0.,2),(44.999,2),(45.,3),(135.,0),(225.,1),(315.,2),(-45.,2),(-45.001,1)]{assert_eq!(multi::java_horizontal(yaw),Some(cardinal));}
    for (yaw,cardinal) in [(0.,0),(std::f32::consts::FRAC_PI_2,3),(std::f32::consts::PI,2),(-std::f32::consts::FRAC_PI_2,1)]{assert_eq!(multi::techcraft_horizontal(yaw),Some(cardinal));}
    use crate::item::{ITEM_PLANKS,ITEM_WOOD_SLAB};
    let p=multi::APP_TABLE;a.player.pos=Vec3::new(p.x as f32+0.5,150.,p.z as f32-2.);
    let d=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.use_right(true);
    assert_eq!((a.craft_grid.width,a.craft_grid.height),(3,3));let layout=inventory_layout(16./9.,3,3);
    let press=|a:&mut App,rect:(f32,f32,f32,f32),right:bool|{a.mouse_ndc=((rect.0+rect.2)/2.,(rect.1+rect.3)/2.);a.ui_click(right);};
    let planks=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==ITEM_PLANKS)).ok_or("multi craft planks absent")?;
    let slabs=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==ITEM_WOOD_SLAB)).ok_or("multi craft slabs absent")?;
    press(&mut a,layout.inventory[planks],false);for i in [0,1,2,6,7,8]{for _ in 0..4{press(&mut a,layout.craft[i],true);}}
    assert!(a.cursor_stack.is_none());press(&mut a,layout.inventory[slabs],false);for i in [3,4,5]{for _ in 0..4{press(&mut a,layout.craft[i],true);}}
    assert!(a.cursor_stack.is_none());assert_eq!(a.craft_grid.preview(&a.recipes,&a.items).map(|s|s.item),Some(runtime::ITEM));
    a.keys.insert(KeyCode::ShiftLeft);press(&mut a,layout.output,false);a.keys.clear();a.close_ui();
    assert_eq!(a.survival.inventory.count_item(runtime::ITEM),4);assert_eq!(a.survival.inventory.count_item(ITEM_PLANKS),0);assert_eq!(a.survival.inventory.count_item(ITEM_WOOD_SLAB),0);
    let shelf_slot=a.survival.inventory.slots[..crate::item::HOTBAR_SLOTS].iter().position(|s|s.is_some_and(|s|s.item==runtime::ITEM)).ok_or("crafted shelf not in hotbar")?;
    a.survival.inventory.set_selected(shelf_slot);let p=multi::APP_PLACE_POINTS[0];a.player.pos=Vec3::new(p.x as f32+0.5,150.,p.z as f32+0.5);a.player.yaw=0.;a.player.pitch=-std::f32::consts::FRAC_PI_2;
    let original=a.world.qa_shelves_multi.clone();a.use_right(true);assert_eq!(a.survival.inventory.count_item(runtime::ITEM),4);assert_eq!(a.world.qa_shelves_multi,original);
    for (i,p) in multi::APP_PLACE_POINTS.into_iter().enumerate(){
        let n=multi::front(i as u8).unwrap();a.player.pos=Vec3::new(p.x as f32+0.5-2.5*n.x as f32,150.,p.z as f32+0.5-2.5*n.z as f32);
        let d=Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        let hit=raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).expect("actual floor placement ray");assert_eq!(hit.place_pos(),p);assert_eq!(hit.normal,IVec3::new(0,1,0));assert_eq!(multi::techcraft_horizontal(a.player.yaw),Some(i as u8));
        a.use_right(true);let placed=a.world.qa_shelves_multi.as_ref().unwrap().get(p).unwrap();assert_eq!(placed.facing,((i+2)%4)as u8);assert!(placed.shelf.slots().iter().all(Option::is_none));assert_eq!(a.survival.inventory.count_item(runtime::ITEM),3-i as u32);
    }
    assert_eq!(a.world.qa_shelves_multi.as_ref().unwrap().len(),8);let bookslot=a.survival.inventory.slots[..crate::item::HOTBAR_SLOTS].iter().position(|s|s.is_some_and(|s|s.item==ITEM_BOOK)).ok_or("book hotbar missing")?;a.survival.inventory.set_selected(bookslot);
    for (i,p) in multi::APP_PLACE_POINTS.into_iter().enumerate(){let f=((i+2)%4)as u8;aim_at(&mut a,p,f,i);a.use_right(true);assert!(a.world.qa_shelves_multi.as_ref().unwrap().get(p).unwrap().shelf.slots()[i].is_some());settle_at(&mut a,multi::comparator_behind(p,f).0,i as u8+1);}
    assert_eq!(a.survival.inventory.count_item(ITEM_BOOK),16);let placed=a.world.qa_shelves_multi.clone();assert!(a.save_game(),"{}",a.error_message);reopen(&mut a)?;assert_eq!(a.world.qa_shelves_multi,placed);
    for (i,p) in multi::APP_PLACE_POINTS.into_iter().enumerate(){let f=((i+2)%4)as u8;aim_at(&mut a,p,f,i);a.use_right(true);settle_at(&mut a,multi::comparator_behind(p,f).0,i as u8+1);}
    assert_eq!(a.survival.inventory.count_item(ITEM_BOOK),20);let placed_empty=a.world.qa_shelves_multi.clone();assert!(a.save_game(),"{}",a.error_message);reopen(&mut a)?;assert_eq!(a.world.qa_shelves_multi,placed_empty);assert_eq!(a.survival.inventory.count_item(runtime::ITEM),0);
    println!("SHELF_MULTI_ACTUAL_PLACEMENT_OK craft_batches=4 exact_inputs=36 real_floor_rays=4 opposite_facings=4 java_yaw_boundary_cases=8 techcraft_cardinal_cases=4 collision_refused=1 item_debits=4 placed_clicks=8 placed_comparator=4 new_positions=4 total_positions=8 placement_reopens=2 books_preserved=1 no_duplicate=1 mining_enabled=0 designated_cells_only=1");
    #[cfg(feature="qa-chiseled-bookshelf-multi-mining")]
    {
        use crate::item::ITEM_IRON_AXE;
        let pts=multi::APP_PLACE_POINTS;
        let bookslot=a.survival.inventory.slots[..crate::item::HOTBAR_SLOTS].iter().position(|s|s.is_some_and(|s|s.item==ITEM_BOOK)).unwrap();
        let magic_slot=a.survival.inventory.slots[..crate::item::HOTBAR_SLOTS].iter().position(|s|*s==Some(magic)).unwrap();
        let hand=a.survival.inventory.slots[..crate::item::HOTBAR_SLOTS].iter().position(Option::is_none).unwrap();
        for i in 0..3{let f=((i+2)%4)as u8;a.survival.inventory.set_selected(bookslot);aim_at(&mut a,pts[i],f,5);a.use_right(true);settle_at(&mut a,multi::comparator_behind(pts[i],f).0,6);}
        a.survival.inventory.set_selected(magic_slot);aim_at(&mut a,pts[1],3,0);a.use_right(true);settle_at(&mut a,multi::comparator_behind(pts[1],3).0,1);
        let filled=a.world.qa_shelves_multi.clone();let before_tools=a.survival.inventory.clone();
        let axe=a.survival.inventory.slots[7].unwrap();let silk=a.survival.inventory.slots[8].unwrap();assert_eq!(axe.item,ITEM_IRON_AXE);assert_eq!(axe.durability,Some(250));assert_eq!(silk.enchants.level(Enchantment::SilkTouch),1);
        a.grabbed=true;a.ui_open=false;a.player.on_ground=true;a.player.in_water=false;a.player.head_in_water=false;a.player.in_lava=false;a.player.flying=false;a.player.gliding=false;a.mouse_left=true;
        let start=|a:&mut App,i:usize,slot:usize|{a.survival.inventory.set_selected(slot);aim_at(a,pts[i],((i+2)%4)as u8,5);};
        let tick=|a:&mut App,n:usize|{for _ in 0..n{a.break_tick(0.05);}};
        start(&mut a,0,hand);tick(&mut a,10);assert!(a.breaking.progress>0.2);a.mouse_left=false;tick(&mut a,1);assert!(a.breaking.target.is_none());a.mouse_left=true;
        tick(&mut a,10);start(&mut a,1,hand);tick(&mut a,1);assert!(a.breaking.progress<0.03);
        start(&mut a,1,8);tick(&mut a,1);assert!(a.breaking.progress>0.13&&a.breaking.progress<0.14);
        tick(&mut a,3);a.player.on_ground=false;tick(&mut a,1);assert!(a.breaking.target.is_none());a.player.on_ground=true;
        a.player.in_water=true;tick(&mut a,8);assert!(a.breaking.target.is_none());a.player.in_water=false;
        a.survival.effects.apply(crate::alchemy::EffectKind::Haste,0,10.);tick(&mut a,8);assert!(a.breaking.target.is_none());a.survival.effects=Default::default();
        aim(&mut a,0,0);tick(&mut a,8);assert!(a.breaking.target.is_none());assert_eq!(a.world.qa_shelves_multi,filled);assert_eq!(a.survival.inventory.slots,before_tools.slots);assert!(a.drops.is_empty());
        start(&mut a,0,hand);tick(&mut a,44);assert!(a.world.qa_shelves_multi.as_ref().unwrap().get(pts[0]).is_some());tick(&mut a,1);assert_eq!(a.world.get_block(pts[0]),crate::block::AIR);assert_eq!(a.drops.len(),1);settle_at(&mut a,multi::comparator_behind(pts[0],2).0,0);
        start(&mut a,1,8);let overflow=crate::drops::DroppedItem::from_block(ItemStack::new(&a.items,crate::item::ITEM_STONE,1),pts[1]);let original_drops=a.drops.clone();a.drops.resize(crate::drops::DROP_ARCHIVE_LIMIT,overflow);
        let before=a.world.qa_shelves_multi.clone();tick(&mut a,8);assert_eq!(a.world.qa_shelves_multi,before);assert_eq!(a.survival.inventory.slots[8],Some(silk));assert_eq!(a.drops.len(),crate::drops::DROP_ARCHIVE_LIMIT);a.drops=original_drops;
        tick(&mut a,7);assert!(a.world.qa_shelves_multi.as_ref().unwrap().get(pts[1]).is_some());tick(&mut a,1);assert_eq!(a.world.get_block(pts[1]),crate::block::AIR);assert_eq!(a.survival.inventory.slots[8].unwrap().durability,Some(249));assert_eq!(a.drops.len(),4);assert_eq!(a.drops[1].stack,magic);assert_eq!(a.drops[3].stack,ItemStack::new(&a.items,runtime::ITEM,1));settle_at(&mut a,multi::comparator_behind(pts[1],3).0,0);
        start(&mut a,2,7);tick(&mut a,7);assert!(a.world.qa_shelves_multi.as_ref().unwrap().get(pts[2]).is_some());tick(&mut a,1);assert_eq!(a.world.get_block(pts[2]),crate::block::AIR);assert_eq!(a.survival.inventory.slots[7].unwrap().durability,Some(249));assert_eq!(a.drops.len(),5);settle_at(&mut a,multi::comparator_behind(pts[2],0).0,0);
        start(&mut a,3,8);tick(&mut a,8);assert_eq!(a.world.get_block(pts[3]),crate::block::AIR);assert_eq!(a.survival.inventory.slots[8].unwrap().durability,Some(248));assert_eq!(a.drops.len(),6);assert_eq!(a.drops[5].stack,ItemStack::new(&a.items,runtime::ITEM,1));
        a.mouse_left=false;tick(&mut a,1);let expected=a.drops.clone();let inventory=a.survival.inventory.clone();assert_eq!(a.world.qa_shelves_multi.as_ref().unwrap().len(),4);assert!(a.save_game(),"{}",a.error_message);reopen(&mut a)?;assert_eq!(a.drops,expected);assert_eq!(a.survival.inventory.slots,inventory.slots);
        for p in pts{for _ in 0..30{crate::drops::update_drops(&mut a.drops,&a.world,Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5),&mut a.survival.inventory,&a.items,0.05);}}
        assert!(a.drops.is_empty());assert_eq!(a.survival.inventory.count_item(runtime::ITEM),2);assert_eq!(a.survival.inventory.count_item(ITEM_BOOK),20);assert_eq!(a.survival.inventory.count_item(ITEM_ENCHANTED_BOOK),4);
        assert!(a.save_game(),"{}",a.error_message);reopen(&mut a)?;assert!(a.drops.is_empty());assert_eq!(a.survival.inventory.count_item(runtime::ITEM),2);
        println!("SHELF_MULTI_ACTUAL_MINING_OK hand_increments=45 axe_increments=8 release_cancel=1 target_cancel=1 tool_cancel=1 airborne_refused=1 water_refused=1 effects_refused=1 fixture_refused=1 overflow_atomic=1 books=4 silk_blocks=2 tool_wear=3 comparator_clear=3 reopens=2 pickup=6 java_packet_timing=0");
    }
    assert!(a.load_save_from(&root.join("mundos/not-signed/mundo.dvxl")).is_err());
    let before=std::fs::read(&path).unwrap();let extra=root.join("mundos/qa-estante/qa-shelf-multi-app-world.txt");std::fs::remove_file(&extra).unwrap();
    assert!(a.load_save_from(&path).is_err());assert!(!a.save_game());assert_eq!(std::fs::read(&path).unwrap(),before);
    // Restore only the proof-owned marker so a subsequent process refusal
    // can inspect the actual completed snapshot, not a broken package tree.
    std::fs::write(&extra,b"TECHCRAFT SHELF MULTI APP ROOM 1\n").unwrap();
    println!("SHELF_MULTI_ACTUAL_APP_OK facings=4 live_rays=49 insertions=24 removals=24 exact_slot_threshold_cases=48 wrong_face_cases=12 comparator_ticks=48 independent_signal=1 named_books=20 exact_enchanted=4 reopens=2 normal_refused=1 marker_refused=1 previous_bytes_exact=1 placement_enabled=1 mining_enabled=0 synthetic_only=1");
    Ok(())
}
