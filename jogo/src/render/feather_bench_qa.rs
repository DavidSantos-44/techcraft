
use super::*;
use crate::{feather_falling_core::{Profile,Identity,Candidate,Level},damage_window::DamageWindow,
    item::{ArmorSlot,ItemStack,ITEM_IRON_BOOTS,ITEM_BOOK,ITEM_ENCHANTED_BOOK},pearl_kinematics::{apply_fall_damage_qa,FallDamage}};
use std::path::Path;
use crate::chunk::Chunk;
const SEED:u64=910120;
const SLUG:&str="qa-passos-leves";
const ROOT_MARKER:&str="qa-feather-root.txt";
const WORLD_MARKER:&str="qa-feather-world.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA FEATHER ROOT 1\n";
const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA FEATHER WORLD 1\n";
const MARKERS:[(IVec3,crate::block::BlockId);3]=[(IVec3::new(3,149,3),crate::block::GOLD_BLOCK),
    (IVec3::new(4,149,3),crate::block::EMERALD_BLOCK),(IVec3::new(5,149,3),crate::block::DIAMOND_BLOCK)];
fn real(path:&Path,dir:bool)->bool{
    let Ok(m)=std::fs::symlink_metadata(path)else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(path:&Path,magic:&[u8])->bool{
    real(path,false)&&std::fs::metadata(path).is_ok_and(|m|m.len()==magic.len()as u64)
        &&std::fs::read(path).ok().as_deref()==Some(magic)
}
fn scoped(root:&Path,path:&Path,w:&World)->bool{
    let dir=root.join("mundos").join(SLUG);let expected=dir.join(crate::shell::WORLD_SAVE_FILE);
    real(root,true)&&real(&root.join("mundos"),true)&&real(&dir,true)&&real(path,false)
        &&expected.canonicalize().ok().zip(path.canonicalize().ok()).is_some_and(|(a,b)|a==b)
        &&marker(&root.join(ROOT_MARKER),ROOT_MAGIC)&&marker(&dir.join(WORLD_MARKER),WORLD_MAGIC)
        &&w.seed==SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Ownership{Owned(Identity),Equipped(Identity)}
/// Equipped is a claim, not a second item. While equipped the sole real
/// stack is in SurvivalState::armor[3]. Never serialized in ordinary save.
pub(super) struct Session{profile:Profile,owner:Ownership,donor:Option<Identity>,window:DamageWindow,clock:f32}
impl Session{
    pub(super) fn tick(&mut self,dt:f32){
        if !dt.is_finite()||dt<=0.{return;}
        self.clock+=dt.min(0.25);
        while self.clock+1e-6>=0.05{self.clock=(self.clock-0.05).max(0.);self.window.tick();}
    }
    fn verify(&self,source:&str,s:&SurvivalState,items:&ItemRegistry)->Option<u8>{
        if !self.profile.fall_source_eligible(source){return None;}
        match self.owner{
            Ownership::Owned(_)=>Some(0),
            Ownership::Equipped(id) if s.armor[ArmorSlot::Boots as usize]==Some(id.stack)
                &&self.profile.eligible_boots(id.stack,ArmorSlot::Boots,items)=>Some(id.feather?.get()),
            Ownership::Equipped(_)=>None,
        }
    }
}
impl App{
    /// Internal App fixture entry only; compiled in cfg(test) and two QA
    /// features, not a new way to authorize a normal process.
    fn open_feather_bench_for_test_root(&mut self,root:&Path,source:&Path,boot_slot:usize)->bool{
        if self.feather_bench.is_some()||self.ui_open||self.cursor_stack.is_some()||self.screen!=ShellScreen::Playing||self.survival.mode.is_creative(){return false;}
        let Some(entry)=self.current_world.as_ref()else{return false;};
        if !scoped(root,&entry.save_path,&self.world){return false;}
        let Ok(canonical)=source.canonicalize()else{return false;};
        let Ok(root_canonical)=root.canonicalize()else{return false;};
        if !canonical.starts_with(root_canonical){return false;}
        let Some(profile)=crate::vanilla_data::qa_feather_profile_from_local(source)else{return false;};
        let Some(stack)=self.survival.inventory.slots.get(boot_slot).copied().flatten()else{return false;};
        if !profile.eligible_boots(stack,ArmorSlot::Boots,&self.items){return false;}
        self.close_ui();
        self.survival.inventory.slots[boot_slot]=None;
        self.feather_bench=Some(Session{profile,owner:Ownership::Owned(Identity{stack,feather:None}),donor:None,window:DamageWindow::default(),clock:0.});true
    }
    fn feather_bench_table_book(&mut self,slot:usize,power:u32,chosen:Candidate)->bool{
        let Some(s)=self.feather_bench.as_mut()else{return false;};
        if s.donor.is_some(){return false;}
        let Some(stack)=self.survival.inventory.slots.get(slot).copied().flatten()else{return false;};
        if stack.item!=ITEM_BOOK{return false;}
        let Some(output)=s.profile.apply_table_candidate(Identity{stack,feather:None},power,chosen,&self.items)else{return false;};
        self.survival.inventory.slots[slot]=None;s.donor=Some(output);true
    }
    fn feather_bench_anvil(&mut self)->bool{
        let Some(s)=self.feather_bench.as_mut()else{return false;};
        let (Ownership::Owned(left),Some(right))=(s.owner,s.donor)else{return false;};
        let Some(preview)=s.profile.anvil_book_preview(left,right,&self.items)else{return false;};
        // Only the narrow donor and enchantment component cost are
        // modeled; fixture explicitly pays it via the existing XP API.
        if !self.survival.experience.spend_levels(preview.enchantment_levels){return false;}
        s.owner=Ownership::Owned(preview.output);s.donor=None;true
    }
    fn feather_bench_equip(&mut self)->bool{
        let Some(s)=self.feather_bench.as_mut()else{return false;};
        let Ownership::Owned(id)=s.owner else{return false;};
        let slot=&mut self.survival.armor[ArmorSlot::Boots as usize];
        if slot.is_some()||id.feather.is_none()||!s.profile.eligible_boots(id.stack,ArmorSlot::Boots,&self.items){return false;}
        *slot=Some(id.stack);s.owner=Ownership::Equipped(id);true
    }
    fn feather_bench_unequip(&mut self)->bool{
        let Some(s)=self.feather_bench.as_mut()else{return false;};
        let Ownership::Equipped(id)=s.owner else{return false;};
        let slot=&mut self.survival.armor[ArmorSlot::Boots as usize];
        if *slot!=Some(id.stack){return false;}
        let real=slot.take().unwrap();s.owner=Ownership::Owned(Identity{stack:real,feather:id.feather});true
    }
    /// Outer Option = scoped route recognized; inner = hurt window result.
    /// A rejected hurt-window admission is handled and never falls back.
    pub(super) fn feather_bench_fall(&mut self,raw:f32,source:&str)->Option<Option<FallDamage>>{
        let s=self.feather_bench.as_mut()?;
        let level=s.verify(source,&self.survival,&self.items)?;
        Some(apply_fall_damage_qa(&mut self.survival,&mut s.window,raw,level))
    }
}
#[test]
fn feather_bench_signed_real_app_ownership_fall_and_no_save(){
    use crate::{item::{ItemName,ITEM_IRON_HELMET},enchant::Enchantment,save::PlayerSave};
    let root=std::env::temp_dir().join(format!("tc-feather-bench-{}",std::process::id()));
    std::fs::create_dir(&root).unwrap();
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let local=root.join("local");std::fs::create_dir(&local).unwrap();
    for (name,text) in crate::feather_falling_core::synthetic_files(){let p=local.join(name);std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,text).unwrap();}
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA passos leves",SEED,GameMode::Survival.name()).unwrap();
    assert_eq!(entry.slug,SLUG);
    let mut world=World::new(SEED);world.insert_chunk(Chunk::new(ChunkPos::new(0,0)));for(p,b)in MARKERS{world.set_block_quiet(p,b);}
    let items=ItemRegistry::new();let mut boots=ItemStack::new(&items,ITEM_IRON_BOOTS,1);
    boots.name=ItemName::new("Bota QA");boots.durability=Some(70);boots.enchants.set(Enchantment::Protection,4);
    let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    state.inventory.slots.fill(None);state.armor.fill(None);state.inventory.slots[0]=Some(boots);state.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_BOOK,1));
    // Set actual XP through the normal Experience state.
    state.experience.add((0..10).map(crate::experience::xp_to_next).sum());
    let pos=Vec3::new(8.5,150.,8.5);
    save::save_game(&world,&PlayerSave::new(pos,0.,0.,pos,state),&std::collections::HashMap::new(),&entry.save_path).unwrap();
    let source=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;
    assert!(!app.open_feather_bench_for_test_root(&root,&local,0));assert_eq!(app.survival.inventory.slots[0],Some(boots));
    std::fs::write(root.join(ROOT_MARKER),ROOT_MAGIC).unwrap();std::fs::write(entry.dir.join(WORLD_MARKER),WORLD_MAGIC).unwrap();
    assert!(app.open_feather_bench_for_test_root(&root,&local,0));assert!(app.survival.inventory.slots[0].is_none());
    let book=app.survival.inventory.slots[1].unwrap();
    let cand=app.feather_bench.as_ref().unwrap().profile.candidate(Identity{stack:book,feather:None},23,&app.items).unwrap();
    assert_eq!(cand.level,Level::new(4).unwrap());
    assert!(!app.feather_bench_table_book(1,23,Candidate{weight:0,..cand}));assert_eq!(app.survival.inventory.slots[1],Some(book));
    assert!(app.feather_bench_table_book(1,23,cand));assert!(app.survival.inventory.slots[1].is_none());
    assert_eq!(app.feather_bench.as_ref().unwrap().donor.unwrap().stack.item,ITEM_ENCHANTED_BOOK);
    assert!(app.feather_bench_anvil());let s=app.feather_bench.as_ref().unwrap();
    assert_eq!(s.owner,Ownership::Owned(Identity{stack:boots,feather:Level::new(4)}));assert!(s.donor.is_none());assert_eq!(app.survival.experience.level,6);
    let blocker=ItemStack::new(&app.items,ITEM_IRON_HELMET,1);
    app.survival.armor[3]=Some(blocker);assert!(!app.feather_bench_equip());assert_eq!(app.survival.armor[3],Some(blocker));
    app.survival.armor[3]=None;assert!(app.feather_bench_equip());assert_eq!(app.survival.armor[3],Some(boots));assert!(!app.feather_bench_equip());
    let h=app.survival.health;
    assert!(app.feather_bench_fall(5.,"minecraft:fire").is_none());assert_eq!(app.survival.health,h);
    let got=app.feather_bench_fall(5.,"minecraft:fall").unwrap().unwrap();assert!((got.health_lost-1.8).abs()<1e-5);
    assert!(app.feather_bench_fall(5.,"minecraft:fall").unwrap().is_none());assert_eq!(app.survival.armor[3],Some(boots));
    let mut wrong=boots;wrong.durability=Some(69);app.survival.armor[3]=Some(wrong);
    assert!(app.feather_bench_fall(5.,"minecraft:fall").is_none());assert!(!app.feather_bench_unequip());assert_eq!(app.survival.armor[3],Some(wrong));
    app.survival.armor[3]=Some(boots);assert!(app.feather_bench_unequip());assert!(app.survival.armor[3].is_none());
    assert_eq!(app.feather_bench.as_ref().unwrap().owner,Ownership::Owned(Identity{stack:boots,feather:Level::new(4)}));
    assert!(!app.save_game());assert!(app.load_save_in_preview_scope(&entry.save_path,None).is_err());
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),source);
    for (name,text) in crate::feather_falling_core::synthetic_files(){assert_eq!(std::fs::read_to_string(local.join(name)).unwrap(),text);}
    println!("FEATHER_BENCH_APP_OK signed=1 ordinary_off=1 book=1 anvil=1 xp=4 equipped=1 occupied_refused=1 stack_mismatch_refused=2 fall_helper=1 damage18=1 no_wear=1 duplicate_refused=1 unequip=1 save_load_refused=2 source_unchanged=1");
}
