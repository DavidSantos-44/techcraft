//! Signed disposable T room bridge for the already verified same
//! machine/boat transaction. No ordinary world, save extension or ID.
use super::*;
use crate::{boat_dispenser_qa::{self,Plan,Outcome},item::ITEM_OAK_BOAT};
const SEED:u64=910122;
const SLUG:&str="qa-boat-dispenser";
const ROOT:&str="qa-boat-dispenser-root.txt";
const ROOM:&str="qa-boat-dispenser-room.txt";
const MAGIC_ROOT:&[u8]=b"TECHCRAFT QA BOAT DISPENSER ROOT 1\n";
const MAGIC_ROOM:&[u8]=b"TECHCRAFT QA BOAT DISPENSER ROOM 1\n";
const MARK:[(IVec3,BlockId);3]=[
    (IVec3::new(1,141,1),crate::block::GOLD_BLOCK),
    (IVec3::new(2,141,1),crate::block::EMERALD_BLOCK),
    (IVec3::new(3,141,1),crate::block::DIAMOND_BLOCK)];
fn real(path:&Path,dir:bool)->bool{
    let Ok(m)=std::fs::symlink_metadata(path)else{return false;};
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(path:&Path,magic:&[u8])->bool{
    real(path,false)&&std::fs::metadata(path).is_ok_and(|m|m.len()==magic.len()as u64)
        &&std::fs::read(path).ok().as_deref()==Some(magic)
}
fn scope(world:&World)->bool{
    world.seed==SEED&&world.dimension==Dimension::Overworld
        &&MARK.iter().all(|&(p,b)|world.is_resident(p)&&world.get_block(p)==b)
}
/// Authenticate once at the load boundary. No marker file, canonicalize
/// or other disk work in the machine activation path.
pub(super) fn open(root:&Path,path:&Path,world:&World)->Option<std::path::PathBuf>{
    let dir=root.join("mundos").join(SLUG);
    if !scope(world)||!real(root,true)||!real(&root.join("mundos"),true)||!real(&dir,true)
        ||!real(path,false)||!marker(&root.join(ROOT),MAGIC_ROOT)||!marker(&dir.join(ROOM),MAGIC_ROOM){return None;}
    if path.canonicalize().ok()?!=dir.join(crate::shell::WORLD_SAVE_FILE).canonicalize().ok()?{return None;}
    Some(path.to_path_buf())
}
impl App{
    pub(super) fn boat_dispenser_room(&self)->bool{
        let Some(entry)=self.current_world.as_ref()else{return false;};
        self.base_seed==SEED&&scope(&self.world)&&entry.slug==SLUG
            &&self.boat_dispense_binding.as_ref()==Some(&entry.save_path)
    }
    pub(super) fn dispense_boat_scoped(&mut self,p:IVec3,facing:u8,random:u64){
        // Additional App-only collision checks. No fabricated safe
        // vehicle when an unrepresented entity could overlap the hull.
        match boat_dispenser_qa::plan(&self.world,p,facing){
            Plan::Spawn{position,..}=>{
                let area=crate::vehicle::body(position,crate::boat::HALF_WIDTH,crate::boat::HEIGHT);
                if self.player.aabb().intersects(area)||self.eco.is_some()
                    ||self.mobs.iter().any(|m|m.aabb().intersects(area))
                    ||self.world.armor_stands().iter().any(|v|v.aabb().intersects(area))
                    ||self.carts.records().any(|c|crate::vehicle::body(c.pos,crate::minecart::HALF_WIDTH,crate::minecart::HEIGHT).intersects(area))
                    ||self.horses.records().iter().any(|h|crate::vehicle::body(h.pos,1.0,2.0).intersects(area))
                    ||self.wither.is_some()||self.endgame.boss.is_some()
                    ||!self.endgame.shulkers.guards.is_empty()
                    ||self.world.bees.bees.iter().any(|b|b.phase!=crate::bee::Phase::Inside&&(b.pos-position).length()<3.){
                    return;
                }
            }
            Plan::Eject if self.drops.len()>=crate::drops::DROP_ARCHIVE_LIMIT=>return,
            _=>{}
        }
        match boat_dispenser_qa::activate(&mut self.world,&mut self.boats,p,&self.items,random){
            Outcome::Spawned(_)=>self.redstone.notify_furnace_inventory(&self.world,p),
            Outcome::Ejected(drop)=>{self.drops.push(drop);self.redstone.notify_furnace_inventory(&self.world,p);}
            Outcome::Refused=>{}
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{dispenser::{self,Kind,State},item::ItemName,block::{WATER,AIR,STONE,LEVER_OFF}};
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    #[test]
    fn boat_dispenser_signed_app_pulse_and_reopen(){
        let root=std::env::temp_dir().join(format!("tc-boat-dispenser-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();let _cleanup=Scratch(root.clone());
        let dir=root.join("mundos").join(SLUG);std::fs::create_dir_all(&dir).unwrap();
        let path=dir.join(crate::shell::WORLD_SAVE_FILE);
        let mut a=App::build(AudioEngine::silent_for_test);
        a.world=World::new(SEED);a.base_seed=SEED;a.eco=None;a.screen=ShellScreen::Playing;
        a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
        for(p,b)in MARK{a.world.set_block_quiet(p,b);}
        a.player=Player::new(Vec3::new(10.5,80.,14.5));
        let ps=[IVec3::new(5,80,3),IVec3::new(5,80,6),IVec3::new(5,80,9),IVec3::new(5,80,12)];
        let plain=ItemStack::new(&a.items,ITEM_OAK_BOAT,1);
        let mut named=plain;named.name=ItemName::new("Nau QA");
        for (i,p)in ps.into_iter().enumerate(){
            a.world.set_block_quiet(p,dispenser::block(State{kind:Kind::Dispenser,facing:2,triggered:false}));
            a.world.set_block_quiet(p+IVec3::new(0,0,-1),LEVER_OFF);
            a.world.set_block_quiet(p+IVec3::new(1,0,0),if i==1{AIR}else{WATER});
            // Dry fallback has no water underneath; wet named is not supported.
            a.world.set_block_quiet(p+IVec3::new(1,-1,0),STONE);
            a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(if i==1||i==2{named}else{plain});
        }
        a.current_world=Some(WorldEntry{name:"QA dispenser barco".into(),slug:SLUG.into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        assert!(a.save_game());
        std::fs::write(root.join(ROOT),MAGIC_ROOT).unwrap();std::fs::write(dir.join(ROOM),MAGIC_ROOM).unwrap();
        assert!(!a.boat_dispenser_room());
        // Same world and markers, ordinary App retains legacy special item.
        assert_eq!(a.redstone.toggle_lever(&mut a.world,ps[0]+IVec3::new(0,0,-1)),Some(true));
        a.tick_scoped_redstone(0.);
        for _ in 0..4{a.tick_scoped_redstone(0.05);}
        assert!(a.boats.boats().is_empty());assert_eq!(dispenser::inventory_slot_qa(&a.world,ps[0],0),Some(plain));
        a.boat_dispense_root=Some(root.clone());
        a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;assert!(a.boat_dispenser_room());
        a.player.pos=Vec3::new(6.75,81.5,12.5); // real hull collision
        for p in ps{
            assert_eq!(a.redstone.toggle_lever(&mut a.world,p+IVec3::new(0,0,-1)),Some(true));
        }
        a.tick_scoped_redstone(0.);
        for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert!(a.boats.boats().is_empty());assert!(a.drops.is_empty());
        assert!(a.save_game());a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        assert!(a.boat_dispenser_room());a.player.pos=Vec3::new(6.75,81.5,12.5);
        a.tick_scoped_redstone(0.05);assert!(a.boats.boats().is_empty());
        a.tick_scoped_redstone(0.05);
        assert_eq!(a.boats.boats().len(),1);
        let record=a.boats.boats()[0].record;
        assert_eq!(record.pos,Vec3::new(6.75,81.5,3.5));
        assert_eq!(dispenser::inventory_slot_qa(&a.world,ps[0],0),None);
        assert_eq!(dispenser::inventory_slot_qa(&a.world,ps[1],0),None);
        assert_eq!(dispenser::inventory_slot_qa(&a.world,ps[2],0),Some(named));
        assert_eq!(dispenser::inventory_slot_qa(&a.world,ps[3],0),Some(plain));
        assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack,named);
        assert!(a.save_game());a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        assert_eq!(a.boats.boats()[0].record,record);assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack,named);
        for _ in 0..8{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.boats.boats().len(),1);assert_eq!(a.drops.len(),1);
        // New root marker invalid: no new machine action.
        std::fs::write(dir.join(ROOM),b"wrong").unwrap();
        a.load_save_in_preview_scope(&path,None).unwrap();assert!(!a.boat_dispenser_room());
        println!("BOAT_DISPENSER_APP_OK signed=1 ordinary_off=1 pending_reopen=1 launch=1 dry_named=1 named_refused=1 player_refused=1 real_reopen=2 duplicate=0 bad_marker=1");
    }
}
