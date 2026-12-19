//! Acesso curto para a validação visual do navio gerado pelo menu.
//! Este módulo só existe no executável da prévia.
use super::*;
use crate::end_city_scene::ship_progression::ship_cabin_pose;
use crate::physics::aabb_collides;

impl App {
    pub(super) fn qa_end_native_key(&mut self) {
        let root = std::env::var_os(shell_ui::NATIVE_CITY_QA_ROOT_ENV);
        if let Some(root) = root.as_deref().map(Path::new) {
            if let Err(err) = self.qa_end_native_arrive(root) {
                self.show_error("TESTE DO NAVIO", err.into(), ShellScreen::Paused);
            }
        }
    }

    fn qa_end_native_arrive(&mut self, root: &Path) -> Result<(), &'static str> {
        if self.ui_open || !self.survival.mode.is_creative() { return Ok(()); }
        let entry = self.current_world.as_ref().ok_or("Crie um mundo novo no Criativo.")?;
        let worlds = entry.dir.parent().ok_or("Pasta de testes inválida.")?;
        if !shell_ui::native_city_qa_scope(worlds, root) {
            return Ok(());
        }
        let profile = self.city_profile.as_ref()
            .filter(|s| s.is_native() && s.matches_save_path(&entry.save_path))
            .ok_or("Este mundo ficou com o baú antigo. Crie outro com a seed indicada pelo lançador.")?;
        let plan = profile.plan();
        match self.world.dimension {
            Dimension::Overworld => self.travel_through_final_portal(),
            Dimension::Final => {},
            Dimension::Infernal => return Err("Volte ao mundo normal antes de testar o navio."),
        }
        let markers: Vec<_> = plan.marker_chunks().collect();
        for at in &markers { self.world.ensure_chunk(*at); }
        let frame = self.world.item_frames().iter().copied().find(|f| f.is_supported(&self.world))
            .ok_or("A moldura do navio está ausente ou sem suporte.")?;
        let chunk = ChunkPos::from_world(frame.at.x, frame.at.z);
        for z in -1..=1 {
            for x in -1..=1 {
                self.world.ensure_chunk(ChunkPos::new(chunk.x+x,chunk.z+z));
            }
        }
        let center = frame.center();
        let mut feet = Vec::new();
        for dz in -12..=12 {
            for dx in -12..=12 {
                for dy in -12..=4 {
                    let p = Vec3::new(
                        frame.at.x as f32+0.5+dx as f32*0.25,
                        frame.at.y as f32+dy as f32*0.25,
                        frame.at.z as f32+0.5+dz as f32*0.25,
                    );
                    let pl = Player::new(p);
                    if (pl.eye()-center).length() > 2.95 || (pl.eye()-center).dot(frame.normal()) < 0.2 {
                        continue;
                    }
                    let below = Player::new(p-Vec3::new(0.,0.10,0.));
                    if !aabb_collides(&self.world,pl.aabb()) && aabb_collides(&self.world,below.aabb()) {
                        feet.push(p);
                    }
                }
            }
        }
        // Busca primeiro os pontos próximos, sem tocar as células
        // da cidade nem criar outra moldura ou recompensa.
        feet.sort_by(|a,b|(*b-center).length().total_cmp(&(*a-center).length()));
        let pose = ship_cabin_pose(&self.world,frame,&feet).ok_or("Não encontrei um ponto seguro na cabine.")?;
        self.player.pos=pose.pos;
        self.player.vel=Vec3::ZERO;
        self.player.yaw=pose.yaw;
        self.player.pitch=pose.pitch;
        self.fall_peak_y=pose.pos.y;
        self.reset_streaming_around_player();
        println!("END_NATIVE_PREVIEW_ARRIVAL");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use std::{fs,path::PathBuf};

    #[test]
    #[ignore = "precisa de TECHCRAFT_TEST_END_FIXTURE sintética"]
    fn atalho_da_previa_usa_cabine_segura_sem_aceitar_mundo_legado() {
        let jar = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_FIXTURE").unwrap());
        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir=std::env::temp_dir().join(format!("tc-end-short-{}-{stamp}",std::process::id()));
        let root=dir.join(shell_ui::NATIVE_CITY_QA_DIR);
        let worlds=root.join(shell_ui::WORLDS_DIR);
        let mut app=App::build(AudioEngine::silent_for_test);
        assert!(app.create_world_from_menu(&worlds,"Legado",81,GameMode::Creative,Some(&root),None,false).unwrap());
        assert!(app.qa_end_native_arrive(&root).is_err());
        assert_eq!(app.world.dimension,Dimension::Overworld);
        assert!(app.create_world_from_menu(&worlds,"Novo",81,GameMode::Creative,Some(&root),Some(&jar),false).unwrap());
        app.qa_end_native_arrive(&dir).unwrap();
        assert_eq!(app.world.dimension,Dimension::Overworld);
        app.qa_end_native_arrive(&root).unwrap();
        assert_eq!(app.world.dimension,Dimension::Final);
        let (eye,ray)=(app.player.eye(),app.player.look_dir());
        assert!(app.attack_ship_frame(eye,ray));
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_ELYTRA).count(),1);
        assert!(app.save_game());
        let path=app.current_world.as_ref().unwrap().save_path.clone();
        app.load_save_in_preview_scope(&path,None).unwrap();
        app.qa_end_native_arrive(&root).unwrap();
        assert_eq!(app.world.item_frames()[0].state,crate::item_frame::FrameState::Empty);
        fs::remove_dir_all(dir).unwrap();
        println!("END_NATIVE_SHORTCUT_OK");
    }
}
