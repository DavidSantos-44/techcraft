//! Test-only transaction session for the source-verified ordinary map
//! clone / lock / zoom subset. No ItemId, native cursor, block, save,
//! App or renderer. Transfer/return policies are conservative technical
//! contracts, not claims about Java ScreenHandler click/close ordering.
use crate::cartography_core::{CartographySlots,Error as MapError,MapId,MapStack,MapStore,MaterialStack,Preview};
use std::num::NonZeroU8;

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Stack{Map(MapStack),Material(MaterialStack)}
impl Stack{
    fn count(self)->u8{match self{Self::Map(x)=>x.count.get(),Self::Material(x)=>x.count.get()}}
    fn same(self,other:Self)->bool{match(self,other){(Self::Map(a),Self::Map(b))=>a.id==b.id,(Self::Material(a),Self::Material(b))=>a.kind==b.kind,_=>false}}
    fn with_count(self,n:NonZeroU8)->Self{match self{Self::Map(mut x)=>{x.count=n;Self::Map(x)},Self::Material(mut x)=>{x.count=n;Self::Material(x)}}}
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Caps{pub map:NonZeroU8,pub material:NonZeroU8}
impl Caps{fn capacity(self,s:Stack)->u8{match s{Stack::Map(_)=>self.map.get(),Stack::Material(_)=>self.material.get()}}}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Error{Closed,WrongSlot,InvalidStack,Capacity,StaleLease,RevisionOverflow,Core(MapError)}
impl From<MapError> for Error{fn from(e:MapError)->Self{Self::Core(e)}}
fn validate(s:Stack,store:&MapStore,caps:Caps)->Result<(),Error>{
    if s.count()>caps.capacity(s){return Err(Error::InvalidStack);}
    if let Stack::Map(m)=s{if store.get(m.id).is_none(){return Err(Error::InvalidStack);}}
    Ok(())
}
fn validate_slot(s:Option<Stack>,store:&MapStore,caps:Caps)->Result<(),Error>{if let Some(s)=s{validate(s,store,caps)?;}Ok(())}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum InputSlot{Map, Material}
impl InputSlot{
    fn admits(self,s:Stack)->bool{matches!((self,s),(Self::Map,Stack::Map(_))|(Self::Material,Stack::Material(_)))}
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct OutputLease{session_revision:u64,preview:Preview}
impl OutputLease{pub fn result(self)->MapStack{self.preview.result}}

/// A detached menu-session witness. The result is a lease, never a
/// stored third stack. The caller cannot mutate the input fields or the
/// cursor except through validated transfer methods.
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct Session{slots:CartographySlots,cursor:Option<Stack>,caps:Caps,revision:u64,closed:bool}
impl Session{
    pub fn new(caps:Caps)->Self{Self{slots:CartographySlots::default(),cursor:None,caps,revision:0,closed:false}}
    pub fn cursor(&self)->Option<Stack>{self.cursor}
    pub fn inputs(&self)->CartographySlots{self.slots}
    pub fn closed(&self)->bool{self.closed}
    fn open(&self)->Result<(),Error>{if self.closed{Err(Error::Closed)}else{Ok(())}}
    fn next_revision(&self)->Result<u64,Error>{self.revision.checked_add(1).ok_or(Error::RevisionOverflow)}

    /// Explicit exchange with a caller-owned slot. This is an ownership
    /// transfer primitive, not a reproduction of Java shift or click modes.
    pub fn exchange_cursor(&mut self,external:&mut Option<Stack>,store:&MapStore)->Result<bool,Error>{
        self.open()?;validate_slot(self.cursor,store,self.caps)?;validate_slot(*external,store,self.caps)?;
        if self.cursor==*external{return Ok(false);}
        let next=self.next_revision()?;
        std::mem::swap(&mut self.cursor,external);self.revision=next;Ok(true)
    }

    pub fn click_input(&mut self,which:InputSlot,store:&MapStore)->Result<bool,Error>{
        self.open()?;validate_slot(self.cursor,store,self.caps)?;
        let original=match which{InputSlot::Map=>self.slots.input.map(Stack::Map),InputSlot::Material=>self.slots.material.map(Stack::Material)};
        validate_slot(original,store,self.caps)?;
        if self.cursor.is_some_and(|s|!which.admits(s)){return Err(Error::WrongSlot);}
        // Own only two local copies until validation and capacity succeed.
        let mut dest=original;let mut cursor=self.cursor;
        match(dest,cursor){
            (Some(a),Some(b)) if a.same(b)=>{
                let room=self.caps.capacity(a)-a.count();
                let n=room.min(b.count());if n==0{return Err(Error::Capacity);}
                dest=Some(a.with_count(NonZeroU8::new(a.count()+n).unwrap()));
                cursor=NonZeroU8::new(b.count()-n).map(|c|b.with_count(c));
            }
            _=>std::mem::swap(&mut dest,&mut cursor),
        }
        if dest==original&&cursor==self.cursor{return Ok(false);}
        let next=self.next_revision()?;
        match (which,dest){
            (InputSlot::Map,Some(Stack::Map(x)))=>self.slots.input=Some(x),
            (InputSlot::Map,None)=>self.slots.input=None,
            (InputSlot::Material,Some(Stack::Material(x)))=>self.slots.material=Some(x),
            (InputSlot::Material,None)=>self.slots.material=None,
            _=>return Err(Error::WrongSlot),
        }
        self.cursor=cursor;self.revision=next;Ok(true)
    }

    pub fn preview(&self,store:&MapStore)->Result<OutputLease,Error>{
        self.open()?;validate_slot(self.slots.input.map(Stack::Map),store,self.caps)?;
        validate_slot(self.slots.material.map(Stack::Material),store,self.caps)?;
        Ok(OutputLease{session_revision:self.revision,preview:self.slots.preview(store)?})
    }

    /// An authenticated result lease cannot outlive a slot/cursor change,
    /// a changed source map, or a changed allocation lease. The exact
    /// MapStore core is the only operation that allocates/debits. No
    /// fallible step follows the successful core commit.
    pub fn take_output(&mut self,store:&mut MapStore,lease:OutputLease)->Result<MapStack,Error>{
        self.open()?;
        if self.preview(store).ok()!=Some(lease){return Err(Error::StaleLease);}
        validate_slot(self.cursor,store,self.caps)?;
        let mut dest=match self.cursor{None=>None,Some(Stack::Map(m))=>Some(m),Some(Stack::Material(_))=>return Err(Error::WrongSlot)};
        let next=self.next_revision()?;
        let mut slots=self.slots;
        slots.take(store,lease.preview,&mut dest,self.caps.map)?;
        // CartographySlots::take has just written Some, never None.
        let result=dest.expect("successful core output has a destination");
        self.slots=slots;self.cursor=Some(Stack::Map(result));self.revision=next;Ok(result)
    }

    /// Conservative all-or-none ownership return to caller-provided slots.
    /// No assertion that Java uses this order, drops on overflow, or shares
    /// this refusal. Those require a real ScreenHandler source/route audit.
    pub fn close_return(&mut self,store:&MapStore,inventory:&mut [Option<Stack>])->Result<(),Error>{
        self.open()?;let next=self.next_revision()?;
        let mut planned=inventory.to_vec();
        for &x in &planned{validate_slot(x,store,self.caps)?;}
        for s in [self.slots.input.map(Stack::Map),self.slots.material.map(Stack::Material),self.cursor].into_iter().flatten(){
            validate(s,store,self.caps)?;
            plan_return(&mut planned,s,self.caps)?;
        }
        inventory.copy_from_slice(&planned);
        self.slots=CartographySlots::default();self.cursor=None;self.closed=true;self.revision=next;Ok(())
    }
}
fn plan_return(inv:&mut [Option<Stack>],s:Stack,caps:Caps)->Result<(),Error>{
    let mut n=s.count();let cap=caps.capacity(s);
    for slot in inv.iter_mut(){if let Some(old)=*slot{if old.same(s){
        let add=n.min(cap-old.count());
        if add>0{*slot=Some(old.with_count(NonZeroU8::new(old.count()+add).unwrap()));n-=add;}
        if n==0{return Ok(());}
    }}}
    if let Some(slot)=inv.iter_mut().find(|x|x.is_none()){
        *slot=Some(s.with_count(NonZeroU8::new(n).unwrap()));Ok(())
    }else{Err(Error::Capacity)}
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{cartography_core::{MapSpec,MapTracking,Material,Operation,MAX_SCALE,PIXELS},dimension::Dimension};
    fn nz(n:u8)->NonZeroU8{NonZeroU8::new(n).unwrap()}
    fn caps()->Caps{Caps{map:nz(64),material:nz(64)}}
    fn map(id:MapId,n:u8)->Stack{Stack::Map(MapStack{id,count:nz(n)})}
    fn mat(kind:Material,n:u8)->Stack{Stack::Material(MaterialStack{kind,count:nz(n)})}
    fn spec(scale:u8)->MapSpec{MapSpec::from_position(-65.,64.,Dimension::Overworld,scale).unwrap()}
    fn load(s:&mut Session,store:&MapStore,which:InputSlot,input:Stack){
        assert!(s.cursor().is_none());let mut ext=Some(input);
        assert!(s.exchange_cursor(&mut ext,store).unwrap());assert!(ext.is_none());
        assert!(s.click_input(which,store).unwrap());assert!(s.cursor().is_none());
    }
    fn unload(s:&mut Session,store:&MapStore)->Stack{let mut ext=None;assert!(s.exchange_cursor(&mut ext,store).unwrap());assert!(s.cursor().is_none());ext.unwrap()}
    #[test]fn cartography_session_clone_lock_zoom_exact_source_and_cursor(){
        let mut store=MapStore::default();let id=store.create(spec(0)).unwrap();
        store.update_color(id,Dimension::Overworld,127,127,241).unwrap();
        let mut s=Session::new(caps());
        load(&mut s,&store,InputSlot::Map,map(id,2));load(&mut s,&store,InputSlot::Material,mat(Material::EmptyMap,2));
        let before=store.encode();let state=s.clone();let lease=s.preview(&store).unwrap();
        assert_eq!(lease.preview.operation,Operation::Clone);assert_eq!(lease.result(),MapStack{id,count:nz(2)});
        assert_eq!(s,state);assert_eq!(store.encode(),before);
        assert_eq!(s.take_output(&mut store,lease).unwrap(),MapStack{id,count:nz(2)});
        assert_eq!(s.cursor(),Some(map(id,2)));assert_eq!(s.inputs().input.unwrap().count,nz(1));assert_eq!(s.inputs().material.unwrap().count,nz(1));
        assert_eq!(store.encode(),before);
        let post=s.clone();assert_eq!(s.take_output(&mut store,lease),Err(Error::StaleLease));assert_eq!(s,post);assert_eq!(store.encode(),before);
        // Take a new output onto the same cursor, not a replay.
        let lease=s.preview(&store).unwrap();assert_eq!(s.take_output(&mut store,lease).unwrap().count,nz(4));
        assert_eq!(unload(&mut s,&store),map(id,4));assert!(s.inputs().input.is_none()&&s.inputs().material.is_none());
        // Lock consumes map + pane, creates an independent pixel snapshot.
        load(&mut s,&store,InputSlot::Map,map(id,1));load(&mut s,&store,InputSlot::Material,mat(Material::GlassPane,1));
        let lease=s.preview(&store).unwrap();assert_eq!(lease.preview.operation,Operation::Lock);assert_eq!(store.len(),1);
        let locked=s.take_output(&mut store,lease).unwrap().id;
        assert_ne!(locked,id);assert!(store.get(locked).unwrap().locked());assert!(!store.get(id).unwrap().locked());
        assert_eq!(store.get(locked).unwrap().color(127,127),Some(241));assert_eq!(unload(&mut s,&store),map(locked,1));
        store.update_color(id,Dimension::Overworld,127,127,77).unwrap();assert_eq!(store.get(locked).unwrap().color(127,127),Some(241));
        // Locked clone keeps same ID; locked expansion/lock is refused.
        load(&mut s,&store,InputSlot::Map,map(locked,1));load(&mut s,&store,InputSlot::Material,mat(Material::Paper,1));
        let old=s.clone();let wire=store.encode();assert_eq!(s.preview(&store),Err(Error::Core(MapError::Locked)));assert_eq!(s,old);assert_eq!(store.encode(),wire);
        s.click_input(InputSlot::Material,&store).unwrap();assert_eq!(unload(&mut s,&store),mat(Material::Paper,1));
        load(&mut s,&store,InputSlot::Material,mat(Material::GlassPane,1));assert_eq!(s.preview(&store),Err(Error::Core(MapError::Locked)));
        s.click_input(InputSlot::Material,&store).unwrap();assert_eq!(unload(&mut s,&store),mat(Material::GlassPane,1));
        load(&mut s,&store,InputSlot::Material,mat(Material::EmptyMap,1));
        let lease=s.preview(&store).unwrap();assert_eq!(s.take_output(&mut store,lease).unwrap().id,locked);assert_eq!(unload(&mut s,&store),map(locked,2));
        // Zoom original, keep old unlocked raster and tracking; new blank.
        load(&mut s,&store,InputSlot::Map,map(id,1));load(&mut s,&store,InputSlot::Material,mat(Material::Paper,1));
        let lease=s.preview(&store).unwrap();assert_eq!(lease.preview.operation,Operation::Zoom);
        let zoom=s.take_output(&mut store,lease).unwrap().id;
        let row=store.get(zoom).unwrap();assert_eq!(row.spec().scale,1);assert_eq!(row.spec().center_x,-192);assert_eq!(row.spec().center_z,64);assert_eq!(row.tracking(),MapTracking::ORDINARY);
        assert_eq!(row.colors().len(),PIXELS);assert!(row.colors().iter().all(|&b|b==0));assert_eq!(store.get(id).unwrap().color(127,127),Some(77));
        assert_eq!(MapStore::decode(&store.encode()).unwrap(),store);
        println!("CARTOGRAPHY_SESSION_TRANSACTIONS_OK clone_count=4 shared_id=1 locked_clone=1 lock_snapshot=1 zoom_fresh=1 replay_refused=1 canonical_codec=1");
    }
    #[test]fn cartography_session_atomic_stale_full_invalid_and_capacity(){
        let mut store=MapStore::default();let id=store.create(spec(0)).unwrap();let id2=store.create(spec(1)).unwrap();
        let mut s=Session::new(caps());load(&mut s,&store,InputSlot::Map,map(id,2));load(&mut s,&store,InputSlot::Material,mat(Material::EmptyMap,2));
        let mut ext=Some(map(id,63));s.exchange_cursor(&mut ext,&store).unwrap();let lease=s.preview(&store).unwrap();
        let before=s.clone();let wire=store.encode();assert_eq!(s.take_output(&mut store,lease),Err(Error::Core(MapError::Capacity)));assert_eq!(s,before);assert_eq!(store.encode(),wire);
        assert_eq!(s.click_input(InputSlot::Material,&store),Err(Error::WrongSlot));assert_eq!(s,before);
        assert_eq!(unload(&mut s,&store),map(id,63));
        let old=s.preview(&store).unwrap();
        let mut ext=Some(map(id2,1));s.exchange_cursor(&mut ext,&store).unwrap();s.click_input(InputSlot::Map,&store).unwrap();
        // Reversible swap restores exact ingredients, but invalidates lease.
        s.click_input(InputSlot::Map,&store).unwrap();assert_eq!(unload(&mut s,&store),map(id2,1));
        let state=s.clone();assert_eq!(s.take_output(&mut store,old),Err(Error::StaleLease));assert_eq!(s,state);assert_eq!(store.encode(),wire);
        let old=s.preview(&store).unwrap();store.update_color(id,Dimension::Overworld,0,0,1).unwrap();let wire=store.encode();
        assert_eq!(s.take_output(&mut store,old),Err(Error::StaleLease));assert_eq!(s,state);assert_eq!(store.encode(),wire);
        let mut bad_store=MapStore::default();for _ in 0..3{bad_store.create(spec(0)).unwrap();}
        let mut invalid=Some(map(bad_store.id_from_value(2).unwrap(),1));
        assert_eq!(s.exchange_cursor(&mut invalid,&store),Err(Error::InvalidStack));assert_eq!(s,state);assert!(invalid.is_some());
        let mut oversized=Some(mat(Material::Paper,65));assert_eq!(s.exchange_cursor(&mut oversized,&store),Err(Error::InvalidStack));assert_eq!(s,state);assert_eq!(store.encode(),wire);
        let mut material_cursor=Some(mat(Material::Paper,1));s.exchange_cursor(&mut material_cursor,&store).unwrap();let lease=s.preview(&store).unwrap();let state=s.clone();
        assert_eq!(s.take_output(&mut store,lease),Err(Error::WrongSlot));assert_eq!(s,state);assert_eq!(store.encode(),wire);
        // Checked allocation lease, scale cap, capacity and revision overflow.
        let mut t=Session::new(caps());load(&mut t,&store,InputSlot::Map,map(id,1));load(&mut t,&store,InputSlot::Material,mat(Material::Paper,1));
        let old=t.preview(&store).unwrap();store.create(spec(0)).unwrap();let wire=store.encode();let state=t.clone();assert_eq!(t.take_output(&mut store,old),Err(Error::StaleLease));assert_eq!(t,state);assert_eq!(store.encode(),wire);
        let max=store.create(spec(MAX_SCALE)).unwrap();let mut max_session=Session::new(caps());load(&mut max_session,&store,InputSlot::Map,map(max,1));load(&mut max_session,&store,InputSlot::Material,mat(Material::Paper,1));let state=max_session.clone();assert_eq!(max_session.preview(&store),Err(Error::Core(MapError::InvalidScale)));assert_eq!(max_session,state);
        while store.create(spec(0)).is_ok(){}let wire=store.encode();let state=t.clone();assert_eq!(t.preview(&store),Err(Error::Core(MapError::Capacity)));assert_eq!(t,state);assert_eq!(store.encode(),wire);
        t.revision=u64::MAX;let state=t.clone();let mut ext=Some(mat(Material::Paper,1));assert_eq!(t.exchange_cursor(&mut ext,&store),Err(Error::RevisionOverflow));assert_eq!(t,state);assert!(ext.is_some());
        println!("CARTOGRAPHY_SESSION_ATOMIC_OK cursor_full=1 wrong_slot=2 stale_session=1 stale_source=1 stale_allocation=1 invalid_id=1 overcap=1 scale_cap=1 store_cap=1 revision_overflow=1");
    }
    #[test]fn cartography_session_registry_inert(){
        let items=crate::item::ItemRegistry::new();
        assert_eq!(items.get(crate::item::ITEM_TREASURE_MAP).unwrap().max_stack,1);
        assert!(items.ids().all(|id|!matches!(id.0,4206..=4209|65000..=65002)));
        assert!(crate::crafting::recipes().iter().all(|r|r.output!=crate::item::ITEM_TREASURE_MAP));
        println!("CARTOGRAPHY_SESSION_REGISTRY_INERT_OK legacy_treasure=1809 candidate_ids_absent=7 ordinary_recipe_unchanged=1 registration=0");
    }
    #[test]fn cartography_session_close_return_all_or_none(){
        let mut store=MapStore::default();let id=store.create(spec(0)).unwrap();let other=store.create(spec(0)).unwrap();
        let mut s=Session::new(caps());
        load(&mut s,&store,InputSlot::Map,map(id,3));load(&mut s,&store,InputSlot::Material,mat(Material::Paper,4));
        let mut ext=Some(map(other,2));s.exchange_cursor(&mut ext,&store).unwrap();
        let snapshot=s.clone();let bytes=store.encode();
        // First two return plans can make progress; third cannot. No
        // mutation of the real inventory or the session is published.
        let mut inv=[Some(map(id,61)),Some(mat(Material::Paper,60))];let old=inv;
        assert_eq!(s.close_return(&store,&mut inv),Err(Error::Capacity));assert_eq!(inv,old);assert_eq!(s,snapshot);assert_eq!(store.encode(),bytes);
        let mut inv=[Some(map(id,61)),Some(mat(Material::Paper,60)),None];
        s.close_return(&store,&mut inv).unwrap();assert_eq!(inv,[Some(map(id,64)),Some(mat(Material::Paper,64)),Some(map(other,2))]);
        assert!(s.closed());assert!(s.cursor().is_none()&&s.inputs().input.is_none()&&s.inputs().material.is_none());
        let after=s.clone();let old=inv;
        assert_eq!(s.close_return(&store,&mut inv),Err(Error::Closed));assert_eq!(s,after);assert_eq!(inv,old);assert_eq!(store.encode(),bytes);
        assert_eq!(s.preview(&store),Err(Error::Closed));assert_eq!(s.click_input(InputSlot::Map,&store),Err(Error::Closed));
        println!("CARTOGRAPHY_SESSION_CLOSE_OK partial_plan_rollback=1 all_return=3 closed_repeat_refused=1 store_unchanged=1 no_world_drop_claim=1");
    }
}
