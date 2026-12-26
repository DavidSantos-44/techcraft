//! Entrada de jogo da jukebox experimental, sem áudio embutido.
//! A fila entrega eventos ao transporte local independente; nenhuma
//! faixa procedural substitui música ausente.
use super::*;
use crate::jukebox::{Playback,JUKEBOX_BLOCK};
#[cfg(test)]
use crate::jukebox::SongCatalog;

#[cfg(feature="experimental-jukebox-audio")]
#[derive(Default)]
pub(super) struct RecordNotice{
    active:Option<(crate::audio::RecordKey,&'static str,f32)>,
}
#[cfg(feature="experimental-jukebox-audio")]
impl RecordNotice{
    fn start(&mut self,key:crate::audio::RecordKey,text:Option<&'static str>){
        self.active=text.map(|text|(key,text,3.0));
    }
    fn stop(&mut self,key:crate::audio::RecordKey){
        if self.active.is_some_and(|(k,_,_)|k==key){self.active=None;}
    }
    pub(super) fn advance(&mut self,dt:f32){
        if let Some((_,_,remaining))=&mut self.active{
            *remaining-=dt.max(0.);
            if *remaining<=0.{self.active=None;}
        }
    }
    pub(super) fn append(&self,hud:&mut Vec<crate::hud::HudVertex>,aspect:f32){
        if let Some((_,label,remaining))=self.active{
            crate::hud::push_record_notice(hud,label,aspect,remaining.min(1.));
        }
    }
}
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
    pub(super) fn queue_jukebox_event(&mut self,event:Playback){
        #[cfg(feature="qa-parrot-party-app")]
        if self.selected_parrot_scope(){
            let streamer=&self.streamer;
            for m in self.mobs.iter_mut().filter(|m|m.kind==MobKind::Parrot){
                let mut dance=m.parrot_party;dance.receive(m,&self.world,event,|p|streamer.is_active(ChunkPos::from_world(p.x,p.z)));m.parrot_party=dance;
            }
        }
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
        let held=self.survival.inventory.slots.get(selected).copied().flatten();
        let Some(slot)=self.survival.inventory.slots.get_mut(selected)else{return;};
        if let Some(event)=self.world.jukebox_insert(pos,slot,self.survival.mode){
            self.queue_jukebox_event(event);
            self.redstone.notify(pos);
        } else if let Some(stack)=held.filter(|s|crate::jukebox::disc_name(s.item).is_some()){
            // Falha silenciosa era o defeito relatado: nomear a causa
            // no jogo.log (catálogo local ausente/rejeitado).
            crate::diag::warn(&format!(
                "toca-discos: disco {} nao entrou em {pos:?}: catalogo local com {} musica(s);                  confira a instalacao Java detectada (data/minecraft/jukebox_song)",
                crate::jukebox::disc_name(stack.item).unwrap_or("?"),
                self.world.jukebox_catalog.len()));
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
    pub(super) fn drain_jukebox_removals(&mut self){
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

#[cfg(feature="experimental-jukebox-audio")]
impl App{
    fn jukebox_record_gain(&self,at:IVec3)->[f32;2]{
        // Reusa espacialização da engine, não é medição do Java.
        // Ganho de efeitos/mute atual e estéreo original separado.
        let pos=Vec3::new(at.x as f32+0.5,at.y as f32+0.5,at.z as f32+0.5);
        let Some((gain,pan))=crate::audio::spatialize(self.player.eye(),self.right_vec(),pos)else{return [0.;2];};
        let gain=gain*self.audio.config.sfx_gain();
        [gain*(1.-pan.max(0.)),gain*(1.+pan.min(0.))]
    }
    fn stop_all_jukebox_audio(&mut self){
        self.jukebox_notice.active=None;
        if !self.jukebox_audio_active.is_empty()||self.jukebox_audio_paused{
            self.audio.stop_all_local_records();
            self.jukebox_audio_active.clear();
            self.jukebox_audio_paused=false;
        }
    }
    pub(super) fn sync_jukebox_audio(&mut self,frozen:bool){
        if frozen{
            if !self.jukebox_audio_active.is_empty()&&!self.jukebox_audio_paused{
                self.audio.pause_local_records(true);self.jukebox_audio_paused=true;
            }
            return;
        }
        if self.screen!=ShellScreen::Playing{
            self.stop_all_jukebox_audio();
            self.take_jukebox_events();
            return;
        }
        if self.jukebox_audio_paused{
            self.audio.pause_local_records(false);self.jukebox_audio_paused=false;
        }
        let (reconcile,events)=self.take_jukebox_events();
        if reconcile{self.stop_all_jukebox_audio();}
        for event in events{
            let anchor=Self::jukebox_anchor_of(event);
            let key=crate::audio::RecordKey{dimension:anchor.dimension,at:anchor.pos};
            // Sempre cancelar faixa anterior da posição. Resumed não
            // reinicia nem busca a faixa: política estrita até auditoria
            // da versão Java 1.21.1 na instalação do jogador.
            self.audio.stop_local_record(key);
            self.jukebox_notice.stop(key);
            self.jukebox_audio_active.retain(|(a,_)|*a!=key);
            let Playback::Started{disc,..}=event else{continue;};
            if key.dimension!=self.world.dimension||!self.streamer.is_active(ChunkPos::from_world(key.at.x,key.at.z))||self.jukebox_audio_active.len()>=crate::audio::MAX_LOCAL_RECORDS{continue;}
            if !self.world.jukebox_record(key.at).is_some_and(|r|r.playing&&r.stack.item==disc){continue;}
            let Some(song)=self.world.jukebox_catalog.get(disc)else{continue;};
            let fallback=crate::jukebox::disc_name(disc).map(|name|format!("sounds/records/{name}.ogg"));
            let gain=self.jukebox_record_gain(key.at);
            if let Some(logical)=self.audio.play_local_record(key,&song.sound_event,fallback.as_deref(),gain){
                crate::diag::info(&format!("toca-discos: disco entrou; arquivo local {logical}, evento {}, saida ativa={}, ganho={:.3}",song.sound_event,self.audio.output_active,self.audio.config.sfx_gain()));
                if !self.audio.output_active{crate::diag::warn("toca-discos: dispositivo de audio indisponivel; confira a saida do Windows");}
                self.jukebox_audio_active.push((key,disc));
                self.jukebox_notice.start(key,crate::vanilla_data::global().and_then(|data|data.jukebox_texts.now_playing(disc)));
            } else {
                crate::diag::warn(&format!(
                    "toca-discos: disco entrou mas o audio local nao abriu (evento {}, fallback {:?});                      confira os sons da instalacao (sounds/records)",
                    song.sound_event,fallback));
            }
        }
        // No máximo quatro chaves locais. Evitar faixa órfã mesmo se
        // chunk saiu do raio/foi descarregado, ou registro foi removido
        // por mudança de bloco. Nenhuma nova faixa em chegada fria.
        let mut i=0;
        while i<self.jukebox_audio_active.len(){
            let (key,disc)=self.jukebox_audio_active[i];
            if key.dimension!=self.world.dimension||!self.streamer.is_active(ChunkPos::from_world(key.at.x,key.at.z))||!self.world.jukebox_record(key.at).is_some_and(|r|r.playing&&r.stack.item==disc){
                self.audio.stop_local_record(key);self.jukebox_notice.stop(key);self.jukebox_audio_active.swap_remove(i);continue;
            }
            let gain=self.jukebox_record_gain(key.at);
            // Decoder assíncrono pode falhar depois de abrir o produtor.
            // Não confundir arquivo indexado com PCM efetivamente válido.
            if let Some(crate::music_stream::StreamState::Failed(error))=self.audio.set_local_record_gain_state(key,gain){
                crate::diag::warn(&format!("toca-discos: decode local falhou em {:?}: {error}; disco preservado",key.at));
                self.audio.stop_local_record(key);self.jukebox_notice.stop(key);self.jukebox_audio_active.swap_remove(i);continue;
            }
            i+=1;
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

    #[cfg(feature="experimental-jukebox-audio")]
    #[test]
    fn jukebox_notice_cancels_by_anchor_expires_without_fabrication(){
        let a=crate::audio::RecordKey{dimension:Dimension::Overworld,at:IVec3::new(0,70,0)};
        let b=crate::audio::RecordKey{dimension:Dimension::Final,at:a.at};
        let mut notice=RecordNotice::default();
        notice.start(a,None);assert!(notice.active.is_none());
        notice.start(a,Some("Fixture only"));notice.advance(0.5);notice.stop(b);
        assert_eq!(notice.active,Some((a,"Fixture only",2.5)));
        let mut hud=Vec::new();notice.append(&mut hud,16./9.);
        assert!(!hud.is_empty());assert!(hud.iter().all(|v|v.position.iter().all(|x|x.is_finite()&&x.abs()<=1.)));
        notice.stop(a);assert!(notice.active.is_none());
        notice.start(b,Some("Fixture two"));notice.advance(3.0);assert!(notice.active.is_none());
        println!("JUKEBOX_NOTICE_OK missing=1 different_dimension=1 hud=1 cancellation=1 expiration=1");
    }
    #[cfg(feature="experimental-jukebox-audio")]
    #[test]
    fn jukebox_audio_app_local_pausa_retorno_estrito_menu(){
        struct Scratch(std::path::PathBuf);
        impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        let folder=Scratch(std::env::temp_dir().join(format!("tc-jukebox-audio-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
        let pack=folder.0.join("pack");
        let assets=pack.join("assets/minecraft");
        std::fs::create_dir_all(assets.join("sounds/records")).unwrap();
        // Som criado pelo projeto para o oráculo de teste, nunca asset Mojang.
        std::fs::write(assets.join("sounds/records/own.ogg"),include_bytes!("../../tests/fixtures/music_own_stereo_61s.ogg")).unwrap();
        std::fs::write(assets.join("sounds.json"),br#"{"music_disc.qa":{"sounds":[{"name":"minecraft:records/own","stream":true}]}}"#).unwrap();
        let soundpack=crate::soundpack::load_from_path(&pack,crate::audio::DEFAULT_SAMPLE_RATE).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        app.audio.attach_sound_pack(soundpack);
        let worlds=folder.0.join("worlds");std::fs::create_dir_all(&worlds).unwrap();
        assert!(app.create_world_from_menu(&worlds,"Jukebox áudio",0,GameMode::Survival,None,None,false).unwrap());
        app.screen=ShellScreen::Playing;
        let at=app.player.pos.block_pos()+IVec3::new(0,0,2);
        app.world.set_block_quiet(at,JUKEBOX_BLOCK);
        assert_eq!(crate::audio::material_for_block(JUKEBOX_BLOCK),crate::audio::Material::Wood);
        app.survival.inventory.selected=0;
        let cats=SongCatalog::from_local(&[("cat".into(),br#"{"sound_event":"minecraft:music_disc.qa","description":"fixture","length_in_seconds":6.0,"comparator_output":7}"#.to_vec())]);
        app.world.set_jukebox_catalog(&cats);
        let disc=disc_id("cat").unwrap();
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,disc,1));
        app.jukebox_interact(at);
        app.sync_jukebox_audio(false);
        let key=crate::audio::RecordKey{dimension:app.world.dimension,at};
        assert_eq!(app.jukebox_audio_active,vec![(key,disc)]);
        // Synthetic local label tests the exact UI lifetime, independent of the global installed lang.
        app.jukebox_notice.start(key,Some("Fixture notice"));
        let deadline=std::time::Instant::now()+std::time::Duration::from_secs(10);
        loop{
            app.audio.update(0.01);
            if app.audio.local_record_frames_for_test(key).unwrap()>0{break;}
            assert!(std::time::Instant::now()<deadline);
            std::thread::yield_now();
        }
        let played=app.audio.local_record_frames_for_test(key).unwrap();
        let ticks=app.world.jukebox_record(at).unwrap().ticks;
        app.screen=ShellScreen::Paused;app.sync_jukebox_audio(true);
        for _ in 0..10{app.audio.update(0.02);}
        assert_eq!(app.audio.local_record_frames_for_test(key),Some(played));
        assert_eq!(app.world.jukebox_record(at).unwrap().ticks,ticks);
        assert_eq!(app.jukebox_notice.active,Some((key,"Fixture notice",3.0)));
        app.screen=ShellScreen::Playing;app.sync_jukebox_audio(false);app.audio.update(0.01);
        assert!(app.audio.local_record_frames_for_test(key).unwrap()>played);
        app.tick_jukeboxes(0.05);
        assert_eq!(app.world.jukebox_record(at).unwrap().ticks,ticks+1);
        app.resume_jukebox_dimension_audio();app.sync_jukebox_audio(false);
        assert!(app.jukebox_notice.active.is_none());
        assert_eq!(app.audio.local_record_frames_for_test(key),None);
        assert!(app.world.jukebox_record(at).unwrap().playing);
        // Protege política estrita: Resumed não aciona áudio novamente.
        app.jukebox_interact(at);assert!(app.world.jukebox_record(at).is_none());
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,disc,1));
        app.jukebox_interact(at);app.sync_jukebox_audio(false);
        assert_eq!(app.audio.local_record_frames_for_test(key),Some(0));
        app.jukebox_notice.start(key,Some("Fixture notice"));
        app.screen=ShellScreen::Title;app.sync_jukebox_audio(false);
        assert_eq!(app.audio.local_record_frames_for_test(key),None);
        assert!(app.jukebox_audio_active.is_empty());
        assert!(app.jukebox_notice.active.is_none());
        println!("JUKEBOX_AUDIO_APP_OK local=1 pause=1 same_pcm=1 clock=1 strict_resume_silent=1 menu_stop=1");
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

// QA example only. The synthetic local assets contain deliberately
// invalid opaque bytes, not samples or music; no device output is opened.
#[cfg(feature="qa-jukebox-local-discovery")]
pub fn local_discovery_probe(root:&Path)->Result<(),String>{
    use crate::{jukebox::{JUKEBOX_ITEM,disc_id},block::{AIR,comparator_block}};
    if !root.is_absolute()||!root.symlink_metadata().ok().is_some_and(|m|m.is_dir()&&!m.file_type().is_symlink())
        ||std::fs::read(root.join("qa-jukebox-source-only.txt")).ok().as_deref()!=Some(b"TECHCRAFT QA JUKEBOX SOURCE PROBE 1\n")
        ||root.join("mundos").exists()||std::env::current_dir().ok().and_then(|p|p.canonicalize().ok())!=root.canonicalize().ok(){return Err("QA requires a fresh disposable marker directory".into());}
    let data=crate::vanilla_data::global().ok_or("local catalog missing")?;
    assert_eq!(data.jukebox_songs.len(),2);
    assert!(data.source.contains("1.21.8.jar"),"{}",data.source);
    for (disc,event) in [("cat","minecraft:music_disc.cat"),("13","minecraft:music_disc.13")]{
        assert_eq!(data.jukebox_songs.get(disc_id(disc).unwrap()).unwrap().sound_event,event);
    }
    let pack=crate::soundpack::discover_and_load(crate::audio::DEFAULT_SAMPLE_RATE).ok_or("local asset index missing")?;
    assert!(pack.source().contains("assets"));
    assert_eq!(pack.local_event_file("minecraft:music_disc.cat",Some("sounds/records/cat.ogg"),0).as_deref(),Some("sounds/records/cat.ogg"));
    assert_eq!(pack.local_event_file("minecraft:music_disc.13",Some("sounds/records/13.ogg"),0).as_deref(),Some("sounds/records/13.ogg"));
    assert!(pack.local_event_file("minecraft:music_disc.wait",Some("sounds/records/wait.ogg"),0).is_none());
    let mut app=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("qa-audio.cfg"))));
    app.audio.attach_sound_pack(pack);
    app.create_name="QA Toca discos".into();app.create_seed="0".into();app.create_mode=GameMode::Survival;
    app.create_world();for _ in 0..8{app.shell_after_draw();}
    assert_eq!(app.screen,ShellScreen::Playing,"{}",app.error_message);
    assert_eq!(app.world.jukebox_catalog.len(),2);
    app.screen=ShellScreen::Playing;app.grabbed=true;
    let center=app.player.pos.block_pos();let at=IVec3::new(center.x,center.y+10,center.z);
    for x in -2..=2{for z in -2..=3{
        app.world.set_block_quiet(at+IVec3::new(x,-1,z),STONE);
        for y in 0..=2{app.world.set_block_quiet(at+IVec3::new(x,y,z),AIR);}
    }}
    app.player=Player::new(Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+2.5));
    fn aim(a:&mut App,target:Vec3){let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));}
    app.survival.inventory.selected=0;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,JUKEBOX_ITEM,1));
    aim(&mut app,Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5));
    app.use_right(true);assert_eq!(app.world.get_block(at),JUKEBOX_BLOCK);
    assert!(app.survival.inventory.slots[0].is_none());
    let entry=app.current_world.clone().unwrap();
    let before=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    aim(&mut app,Vec3::new(at.x as f32+0.5,at.y as f32+0.5,at.z as f32+0.5));
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,disc_id("wait").unwrap(),1));
    app.use_right(true);
    assert_eq!(app.held_stack().unwrap().item,disc_id("wait").unwrap());assert!(app.world.jukebox_record(at).is_none());
    let comparator=at+IVec3::new(1,0,0);
    app.world.set_block_quiet(comparator,comparator_block(2,false,0));app.redstone.notify(comparator);
    let item=disc_id("cat").unwrap();
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,item,1));
    app.use_right(true);assert!(app.held_stack().is_none());assert_eq!(app.world.jukebox_record(at).unwrap().stack.item,item);
    assert_eq!(app.world.jukebox_redstone(at),15);
    app.sync_jukebox_audio(false);
    assert_eq!(app.jukebox_audio_active.len(),1,"indexed local transport did not start");
    // Deliberately invalid file: asynchronous decoder fails; transport
    // retires and logs the failure, leaving gameplay clock/disc intact.
    for _ in 0..200{
        app.audio.update(0.05);app.sync_jukebox_audio(false);
        if app.jukebox_audio_active.is_empty(){break;}
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(app.jukebox_audio_active.is_empty(),"opaque payload was not rejected");
    assert!(app.world.jukebox_record(at).unwrap().playing);
    for _ in 0..4{
        app.tick_jukeboxes(0.05);
        app.redstone.tick_for_containers(&mut app.world,0.05,&app.furnaces,&app.chests,&app.items);
    }
    assert_eq!(app.world.jukebox_comparator(at),7);assert_eq!(app.world.jukebox_record(at).unwrap().ticks,4);
    assert_eq!(std::fs::read(&entry.save_path).map_err(|e|e.to_string())?,before);
    assert!(app.save_game(),"{}",app.error_message);app.load_save_from(&entry.save_path)?;
    app.current_world=Some(entry);app.screen=ShellScreen::Playing;app.grabbed=true;
    assert_eq!(app.world.jukebox_catalog.len(),2);
    assert_eq!(app.world.jukebox_record(at).unwrap().stack.item,item);
    assert_eq!(app.world.jukebox_record(at).unwrap().ticks,4);
    aim(&mut app,Vec3::new(at.x as f32+0.5,at.y as f32+0.5,at.z as f32+0.5));
    app.use_right(true);assert!(app.world.jukebox_record(at).is_none());
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==item).count(),1);
    assert!(app.save_game());
    println!("JUKEBOX_LOCAL_1218_APP_OK catalog=2 object_event=1 string_event=1 index=2 missing_file=1 actual_place=1 missing_disc_refused=1 debit=1 pulse=15 comparator=7 opaque_decode_refused=1 native_reopen=1 eject=1 no_device=1");
    Ok(())
}
