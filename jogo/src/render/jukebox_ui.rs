//! Entrada de jogo da jukebox experimental, sem áudio embutido.
//! A fila entrega eventos ao transporte local independente; nenhuma
//! faixa procedural substitui música ausente.
use super::*;
use crate::jukebox::{Playback,JUKEBOX_BLOCK};
#[cfg(test)]
use crate::jukebox::SongCatalog;

impl App{
    pub(super) fn bind_jukebox_catalogs(&mut self){
        let catalog=crate::vanilla_data::global().map(|data|data.jukebox_songs.clone()).unwrap_or_default();
        self.world.set_jukebox_catalog(&catalog);
        for state in &mut self.inactive{state.world.set_jukebox_catalog(&catalog);}
        self.jukebox_tick_acc=0.;
        // Nova sessão/world_id: o consumidor nunca reutiliza áudio
        // de outro save nas mesmas coordenadas. O sinal de reconciliação
        // implica stop_all antes de tratar eventos da sessão nova.
        self.jukebox_events.clear();self.jukebox_event_overflow=true;
    }
    fn jukebox_anchor_of(event:Playback)->crate::jukebox::Anchor{
        match event{Playback::Started{anchor,..}|Playback::Resumed{anchor,..}|Playback::Stopped{anchor,..}=>anchor}
    }
    fn queue_jukebox_event(&mut self,event:Playback){
        let anchor=Self::jukebox_anchor_of(event);
        if let Some(existing)=self.jukebox_events.iter_mut().find(|e|Self::jukebox_anchor_of(**e)==anchor){
            // Inserção real ainda não consumida pelo backend tem
            // precedência sobre mero reset de streaming na mesma âncora.
            if matches!((*existing,event),(Playback::Started{disc:a,..},Playback::Resumed{disc:b,..}) if a==b) {return;}
            *existing=event;return;
        }
        // Fila limitada. Consumidor de áudio reconcilia o mapa de
        // estado atual se ocorreu overflow, nunca deixar música órfã.
        if self.jukebox_events.len()==256{self.jukebox_event_overflow=true;return;}
        self.jukebox_events.push(event);
    }
    #[allow(dead_code)]
    pub(super) fn take_jukebox_events(&mut self)->(bool,Vec<Playback>){
        (std::mem::take(&mut self.jukebox_event_overflow),std::mem::take(&mut self.jukebox_events))
    }
    pub(super) fn jukebox_interact(&mut self,pos:IVec3){
        self.drain_jukebox_removals();
        if self.world.get_block(pos)!=JUKEBOX_BLOCK{return;}
        if self.world.jukebox_record(pos).is_some(){self.eject_jukebox(pos);return;}
        let selected=self.survival.inventory.selected;
        let Some(slot)=self.survival.inventory.slots.get_mut(selected)else{return;};
        if let Some(event)=self.world.jukebox_insert(pos,slot,self.survival.mode){
            self.queue_jukebox_event(event);
            self.redstone.notify(pos);
        }
    }
    pub(super) fn eject_jukebox(&mut self,pos:IVec3){
        let Some(ejected)=self.world.jukebox_eject(pos)else{return;};
        self.deliver_jukebox_ejection(pos,ejected);
    }
    fn deliver_jukebox_ejection(&mut self,pos:IVec3,ejected:crate::jukebox::Ejected){
        // Consumir remoções antes de nova inserção (inclusive futura
        // automação), preserva Stop antigo -> Start novo na ordem.
        // Não deixar voz antiga sobreviver mesmo se o bloco foi reposto.
        if let Some(event)=ejected.playback{self.queue_jukebox_event(event);}
        self.drops.push(DroppedItem::from_block(ejected.stack,pos+IVec3::new(0,1,0)));
        self.redstone.notify(pos);
    }
    fn drain_jukebox_removals(&mut self){
        for (pos,ejected) in self.world.take_jukebox_removals(){
            self.deliver_jukebox_ejection(pos,ejected);
        }
    }
    pub(super) fn prune_jukeboxes(&mut self){
        self.drain_jukebox_removals();
        for pos in self.world.jukebox_orphans(){self.eject_jukebox(pos);}
    }
    pub(super) fn prune_inactive_jukeboxes(&mut self){
        for dim in &mut self.inactive {
            let mut ejections=dim.world.take_jukebox_removals();
            for pos in dim.world.jukebox_orphans(){
                if let Some(ejected)=dim.world.jukebox_eject(pos){ejections.push((pos,ejected));}
            }
            for (pos,ejected) in ejections{
                dim.drops.push(DroppedItem::from_block(ejected.stack,pos+IVec3::new(0,1,0)));
                dim.redstone.notify(pos);
            }
        }
    }
    pub(super) fn tick_jukeboxes(&mut self,dt:f32){
        if self.world.has_jukebox_removals(){self.drain_jukebox_removals();}
        if self.world.jukeboxes.is_empty(){self.jukebox_tick_acc=0.;return;}
        self.jukebox_tick_acc+=dt.max(0.).min(0.25);
        let mut n=0;
        while self.jukebox_tick_acc+1e-6>=0.05&&n<5 {
            self.jukebox_tick_acc=(self.jukebox_tick_acc-0.05).max(0.);n+=1;
            self.prune_jukeboxes();
            let events=self.world.tick_jukeboxes(|cp|self.streamer.is_active(cp));
            for event in events{
                self.redstone.notify(Self::jukebox_anchor_of(event).pos);
                self.queue_jukebox_event(event);
            }
        }
    }
    pub(super) fn stop_jukebox_dimension_audio(&mut self){
        // Parar apenas o transporte, sem modificar o relógio salvo.
        let playing:Vec<_>=self.world.jukeboxes.occupied.iter().filter_map(|(&a,&r)|r.playing.then_some((a,r.stack.item))).collect();
        for (anchor,disc) in playing{self.queue_jukebox_event(Playback::Stopped{anchor,disc});}
        self.jukebox_tick_acc=0.;
    }
    pub(super) fn resume_jukebox_dimension_audio(&mut self){
        let mut resident:Vec<_>=self.world.jukeboxes.occupied.iter()
            .filter_map(|(&a,&r)|self.streamer.is_active(ChunkPos::from_world(a.pos.x,a.pos.z)).then_some((a,r))).collect();
        resident.sort_unstable_by_key(|(a,_)|a.key());
        for (anchor,r) in resident{
            // Recalcular inclusive parado e dados locais ausentes;
            // repor o chunk não pode conservar uma saída velha.
            self.redstone.notify(anchor.pos);
            if r.playing&&self.world.jukebox_catalog.get(r.stack.item).is_some(){
                self.queue_jukebox_event(Playback::Resumed{anchor,disc:r.stack.item,elapsed_ticks:r.ticks});
            }else{
                self.queue_jukebox_event(Playback::Stopped{anchor,disc:r.stack.item});
            }
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{jukebox::{JUKEBOX_ITEM,disc_id},item::ItemName,block::{AIR,comparator_block,comparator_state},save::save_version_of};
    use std::time::{SystemTime,UNIX_EPOCH};

    fn catalog()->SongCatalog{
        SongCatalog::from_local(&[("cat".into(),br#"{"sound_event":"qa:synthetic_disc","description":"fixture","length_in_seconds":2.5,"comparator_output":7}"#.to_vec())])
    }
    fn aim(app:&mut App,target:Vec3){
        let delta=target-app.player.eye();
        app.player.yaw=(-delta.x).atan2(-delta.z);
        app.player.pitch=delta.y.atan2((delta.x*delta.x+delta.z*delta.z).sqrt());
    }
    fn step(app:&mut App,n:usize){
        for _ in 0..n{
            app.tick_jukeboxes(0.05);
            app.redstone.tick_for_containers(&mut app.world,0.05,&app.furnaces,&app.chests,&app.items);
        }
    }
    #[test]
    fn jukebox_app_coloca_toca_salva_reabre_ejeta_comparador(){
        struct Scratch(std::path::PathBuf);
        impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        let folder=Scratch(std::env::temp_dir().join(format!("tc-jukebox-app-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
        std::fs::create_dir_all(&folder.0).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        assert!(app.create_world_from_menu(&folder.0,"Jukebox teste",0,GameMode::Survival,None,None,false).unwrap());
        app.screen=ShellScreen::Playing;app.grabbed=true;
        let (scope_reset,events)=app.take_jukebox_events();assert!(scope_reset&&events.is_empty());
        let entry=app.current_world.clone().unwrap();
        let before=std::fs::read(&entry.save_path).unwrap();
        assert_ne!(save_version_of(&before),Some(67));
        // Plataforma própria de teste na região ativa. Somente a
        // colocação e uso da jukebox acontecem pelo clique do App.
        let center=app.player.pos.block_pos();
        let at=IVec3::new(center.x,center.y+10,center.z);
        for x in -2..=2{for z in -2..=3{
            app.world.set_block_quiet(at+IVec3::new(x,-1,z),STONE);
            for y in 0..=2{app.world.set_block_quiet(at+IVec3::new(x,y,z),AIR);}
        }}
        app.player=Player::new(Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+2.5));
        aim(&mut app,Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5));
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,JUKEBOX_ITEM,1));
        app.survival.inventory.selected=0;app.use_right(true);
        assert_eq!(app.world.get_block(at),JUKEBOX_BLOCK);
        assert!(app.survival.inventory.slots[0].is_none());
        app.world.set_jukebox_catalog(&catalog());
        let comparator=at+IVec3::new(1,0,0);
        app.world.set_block_quiet(comparator,comparator_block(2,false,0));
        app.redstone.notify(comparator);
        let mut disc=ItemStack::new(&app.items,disc_id("cat").unwrap(),1);
        disc.name=ItemName::new("Música do Açude");
        app.survival.inventory.slots[0]=Some(disc);
        aim(&mut app,Vec3::new(at.x as f32+0.5,at.y as f32+0.5,at.z as f32+0.5));
        app.use_right(true);
        assert_eq!(app.world.jukebox_record(at).unwrap().stack,disc);
        assert!(app.survival.inventory.slots[0].is_none());
        assert_eq!(crate::redstone::power_at(&app.world,at+IVec3::new(-1,0,0)),15);
        let (overflow,events)=app.take_jukebox_events();assert!(!overflow);assert_eq!(events.len(),1);
        step(&mut app,17);
        assert_eq!(comparator_state(app.world.get_block(comparator)).unwrap().output,7);
        assert_eq!(app.world.jukebox_record(at).unwrap().ticks,17);
        assert!(app.save_game(),"{}",app.error_message);
        let file=std::fs::read(&entry.save_path).unwrap();
        assert_eq!(save_version_of(&file),Some(67));
        drop(app);
        let mut reopened=App::build(AudioEngine::silent_for_test);
        reopened.load_save_from(&entry.save_path).unwrap();
        // O CI não tem fonte Java; o relógio persiste, catálogo
        // ausente silencia. Reinstala a mesma fixture própria.
        reopened.world.set_jukebox_catalog(&catalog());
        reopened.resume_jukebox_dimension_audio();
        let (scope_reset,events)=reopened.take_jukebox_events();
        assert!(scope_reset);
        assert_eq!(events,vec![Playback::Resumed{anchor:reopened.world.jukebox_anchor(at),disc:disc.item,elapsed_ticks:17}]);
        reopened.current_world=Some(entry.clone());reopened.screen=ShellScreen::Playing;reopened.grabbed=true;
        assert_eq!(reopened.world.jukebox_record(at).unwrap().ticks,17);
        assert_eq!(reopened.world.jukebox_record(at).unwrap().stack,disc);
        step(&mut reopened,33);
        assert!(!reopened.world.jukebox_record(at).unwrap().playing);
        assert_eq!(reopened.world.jukebox_comparator(at),7);
        assert_eq!(reopened.world.jukebox_redstone(at),0);
        aim(&mut reopened,Vec3::new(at.x as f32+0.5,at.y as f32+0.5,at.z as f32+0.5));
        reopened.use_right(true);assert!(reopened.world.jukebox_record(at).is_none());
        assert_eq!(reopened.drops.iter().filter(|d|d.stack==disc).count(),1);
        step(&mut reopened,4);assert_eq!(comparator_state(reopened.world.get_block(comparator)).unwrap().output,0);
        assert!(reopened.save_game(),"{}",reopened.error_message);
        let saved=save::load_game(&entry.save_path).unwrap();
        assert!(saved.world.jukebox_record(at).is_none());
        assert_eq!(saved.world.drop_records().iter().filter(|d|d.stack==disc).count(),1);
        assert_eq!(saved.versao,67);
        println!("JUKEBOX_APP_OK placed=1 consumed=1 compare=7 stopped=50 drop=1 reopened=2 version=67");
    }
    #[test]
    fn jukebox_eventos_sem_faixa_orfa_e_escopo_distinto(){
        use crate::jukebox::Anchor;
        let mut app=App::build(AudioEngine::silent_for_test);
        let pos=IVec3::new(2,70,3);
        let a=Anchor{dimension:Dimension::Overworld,pos};
        let b=Anchor{dimension:Dimension::Final,pos};
        let disc=disc_id("cat").unwrap();
        let start=Playback::Started{anchor:a,disc};
        let stop=Playback::Stopped{anchor:a,disc};
        let resume=Playback::Resumed{anchor:a,disc,elapsed_ticks:0};
        app.queue_jukebox_event(start);app.queue_jukebox_event(stop);
        assert_eq!(app.take_jukebox_events(),(false,vec![stop]));
        app.queue_jukebox_event(stop);app.queue_jukebox_event(start);app.queue_jukebox_event(resume);
        let remote=Playback::Resumed{anchor:b,disc,elapsed_ticks:17};
        app.queue_jukebox_event(remote);
        assert_eq!(app.take_jukebox_events(),(false,vec![start,remote]));
        for x in 0..257{
            let anchor=Anchor{dimension:Dimension::Overworld,pos:IVec3::new(x,70,0)};
            app.queue_jukebox_event(Playback::Started{anchor,disc});
        }
        let (reconcile,events)=app.take_jukebox_events();assert!(reconcile);assert_eq!(events.len(),256);
        app.queue_jukebox_event(start);app.bind_jukebox_catalogs();
        assert_eq!(app.take_jukebox_events(),(true,vec![]));
        println!("JUKEBOX_EVENTS_OK coalesced=1 resume_distinct=1 dimensions=2 cap=256 scope_reset=1");
    }

    #[test]
    fn jukebox_remocao_atomica_criativo_externo_menu_backup(){
        struct Scratch(std::path::PathBuf);
        impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        let folder=Scratch(std::env::temp_dir().join(format!("tc-jukebox-removal-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
        std::fs::create_dir_all(&folder.0).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        assert!(app.create_world_from_menu(&folder.0,"Jukebox remoção",0,GameMode::Survival,None,None,false).unwrap());
        let entry=app.current_world.clone().unwrap();
        let before=std::fs::read(&entry.save_path).unwrap();
        assert!(save::ensure_backup(&entry.save_path).unwrap());
        let backup=save::backup_path(&entry.save_path);
        let version_backup=save::version_backup_path(&entry.save_path,save_version_of(&before).unwrap());
        assert_eq!(std::fs::read(&backup).unwrap(),before);
        app.screen=ShellScreen::Playing;app.grabbed=true;
        let at=app.player.pos.block_pos()+IVec3::new(0,10,0);
        for x in -2..=3{for z in -2..=3{
            app.world.set_block_quiet(at+IVec3::new(x,-1,z),STONE);
            for y in 0..=2{app.world.set_block_quiet(at+IVec3::new(x,y,z),AIR);}
        }}
        app.world.set_jukebox_catalog(&catalog());
        let id=disc_id("cat").unwrap();
        let named=|name:&str|{let mut s=ItemStack::new(&app.items,id,1);s.name=ItemName::new(name);s};
        let creative=named("Criativo");
        let external=named("Externo");
        let quiet=named("Silencioso");
        let distant=named("Dimensão");
        // A quebra real do jogador Creative não dropa o bloco, mas
        // ejeta conteúdo do block entity uma vez (não loot do bloco).
        app.survival.mode=GameMode::Creative;
        app.world.set_block_quiet(at,JUKEBOX_BLOCK);
        app.survival.inventory.selected=0;
        app.survival.inventory.slots[0]=Some(creative);
        app.jukebox_interact(at);
        assert_eq!(app.survival.inventory.slots[0],Some(creative));
        app.survival.inventory.slots[0]=None;
        app.player=Player::new(Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+2.5));
        aim(&mut app,Vec3::new(at.x as f32+0.5,at.y as f32+0.5,at.z as f32+0.5));
        app.mouse_left=true;app.break_tick(1.0);app.mouse_left=false;
        assert_eq!(app.world.get_block(at),AIR);
        assert_eq!(app.drops.iter().filter(|d|d.stack==creative).count(),1);
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==JUKEBOX_ITEM).count(),0);
        app.survival.mode=GameMode::Survival;
        // Ambos caminhos World removem o registro imediatamente.
        // Recolocar antes do tick não pode ressuscitar o disco.
        for (i,stack) in [external,quiet].into_iter().enumerate(){
            let pos=at+IVec3::new(i as i32+1,0,0);
            app.world.set_block_quiet(pos,JUKEBOX_BLOCK);
            let mut slot=Some(stack);assert!(app.world.jukebox_insert(pos,&mut slot,GameMode::Survival).is_some());
            assert!(slot.is_none());
            if i==0{app.world.set_block(pos,AIR);}else{app.world.set_block_quiet(pos,AIR);}
            app.world.set_block_quiet(pos,JUKEBOX_BLOCK);
            assert!(app.world.jukebox_record(pos).is_none());
        }
        assert!(app.world.has_jukebox_removals());
        let dimension=app.inactive[0].dimension;
        let other=&mut app.inactive[0].world;
        other.set_jukebox_catalog(&catalog());other.set_block_quiet(at,JUKEBOX_BLOCK);
        assert!(other.jukebox_automation_insert(at,&mut Some(distant)).is_some());
        other.set_block_quiet(at,AIR);
        assert!(other.has_jukebox_removals());
        // Nenhum tick entre remoção/reposição e a opção real Salvar e
        // voltar ao menu. Também drena a dimensão inativa.
        app.screen=ShellScreen::Paused;app.save_and_title();
        assert_eq!(app.screen,ShellScreen::Title,"{}",app.error_message);
        assert!(app.world.take_jukebox_removals().is_empty());
        for stack in [creative,external,quiet]{assert_eq!(app.drops.iter().filter(|d|d.stack==stack).count(),1);}
        let saved=save::load_game(&entry.save_path).unwrap();
        assert_eq!(saved.versao,67);
        for stack in [creative,external,quiet]{assert_eq!(saved.world.drop_records().iter().filter(|d|d.stack==stack).count(),1);}
        let other=saved.others.iter().find(|d|d.dimension==dimension).unwrap();
        assert_eq!(other.world.drop_records().iter().filter(|d|d.stack==distant).count(),1);
        assert_eq!(saved.world.get_block(at+IVec3::new(1,0,0)),JUKEBOX_BLOCK);
        assert!(saved.world.jukebox_record(at+IVec3::new(1,0,0)).is_none());
        let mut reopened=App::build(AudioEngine::silent_for_test);
        reopened.load_save_from(&entry.save_path).unwrap();
        reopened.current_world=Some(entry.clone());reopened.screen=ShellScreen::Paused;
        reopened.save_and_title();
        assert_eq!(reopened.screen,ShellScreen::Title,"{}",reopened.error_message);
        let final_save=save::load_game(&entry.save_path).unwrap();
        for stack in [creative,external,quiet]{assert_eq!(final_save.world.drop_records().iter().filter(|d|d.stack==stack).count(),1);}
        assert_eq!(final_save.others.iter().find(|d|d.dimension==dimension).unwrap().world.drop_records().iter().filter(|d|d.stack==distant).count(),1);
        assert_eq!(std::fs::read(&backup).unwrap(),before);
        assert_eq!(std::fs::read(&version_backup).unwrap(),before);
        println!("JUKEBOX_REMOVAL_APP_OK creative=1 external=2 inactive=1 replacement_empty=2 menu=2 backup=1 duplicates=0");
    }

}
