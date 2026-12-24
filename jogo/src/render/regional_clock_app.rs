//! Only the dedicated new authenticated T scene can own the bridge.
use super::*;
use crate::regional_clock_qa::app::{self as clock,Session};
pub(super) enum FrameOwner{None,Regional,#[cfg(feature="qa-omen-app")]Omen(crate::omen_qa::Phase)}
impl App{
    pub(super) fn capture_qa_clock_frame(&self)->FrameOwner{
        #[cfg(feature="qa-omen-app")]
        if let Some(q)=self.omen_app.as_ref(){
            // Conflicting owners are invalid, not two independent dispatches.
            if self.regional_clock_session.is_some(){return FrameOwner::None;}
            return if self.omen_clock_frame_ready(){FrameOwner::Omen(q.phase_for_entry())}else{FrameOwner::None};
        }
        if self.regional_clock_frame_ready(){FrameOwner::Regional}else{FrameOwner::None}
    }
    pub(super) fn complete_qa_clock_frame(&mut self,owner:FrameOwner,dt:f32){
        match owner{
            FrameOwner::None=>{},
            FrameOwner::Regional=>{
                #[cfg(feature="qa-omen-app")]
                if self.omen_app.is_some(){return;}
                if self.regional_clock_frame_ready(){if let Some(clock)=self.regional_clock_session.as_mut(){let _=clock.completed_frame(dt);}}
            }
            #[cfg(feature="qa-omen-app")]
            FrameOwner::Omen(before)=>{
                if self.regional_clock_session.is_none()&&self.omen_clock_frame_ready(){self.complete_omen_frame(dt,before);}
            }
        }
    }

    fn regional_clock_root(&self)->Option<std::path::PathBuf>{
        #[cfg(test)]if let Some(root)=self.regional_clock_test_root.as_ref(){return Some(root.clone());}
        crate::launch_root::authenticated_general_root("T").map(Path::to_owned)
    }
    pub(super) fn begin_regional_clock(&mut self,entry:&WorldEntry)->Result<(),String>{
        let Some(root)=self.regional_clock_root()else{return Ok(());};
        if entry.slug!=clock::SLUG{return Ok(());}
        if entry.seed!=Some(clock::SEED)||self.base_seed!=clock::SEED||self.world.dimension!=Dimension::Overworld
            ||self.world.seed!=clock::SEED||self.survival.mode!=GameMode::Survival{return Err("Identidade QA do relógio regional inválida".into());}
        self.regional_clock_session=Some(Session::begin(&root,&entry.save_path).map_err(|e|format!("Relógio regional QA: {e:?}"))?);Ok(())
    }
    pub(super) fn reopen_regional_clock(&self,path:&Path)->Result<Option<Session>,String>{
        let Some(root)=self.regional_clock_root()else{return Ok(None);};
        if path.parent().and_then(Path::file_name).and_then(|s|s.to_str())!=Some(clock::SLUG){return Ok(None);}
        Session::open(&root,path).map(Some).map_err(|e|format!("Relógio regional QA: {e:?}"))
    }
    pub(super) fn regional_clock_frame_ready(&self)->bool{
        self.screen==ShellScreen::Playing&&!self.survival.is_dead()&&self.loading.is_none()&&self.advancement_screen.is_none()
            &&self.world.is_resident(self.player.pos.block_pos())
            &&self.regional_clock_session.as_ref().zip(self.current_world.as_ref()).is_some_and(|(clock,entry)|clock.matches(&entry.save_path,self.base_seed,&self.world))
    }
}
