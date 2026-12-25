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
        if state.facing!=0||!state.valid(&self.world){return;}
        let eye=self.player.eye();let dir=self.player.look_dir();
        let Some(hit)=raycast(&self.world,eye,dir,4.5)else{return;};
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
