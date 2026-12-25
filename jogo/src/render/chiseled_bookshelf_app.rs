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
