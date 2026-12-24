use super::*;
use crate::masmorra as m;
impl App {
    pub(super) fn visitar_masmorra(&mut self) {
        if self.world.dimension != Dimension::Overworld {
            return;
        }
        let mut e = std::mem::take(&mut self.world.masmorra);
        let novos = e.visitar(
            &self.world,
            self.player.pos,
            &mut self.chests,
            &mut self.structures,
            &self.items,
        );
        self.world.masmorra = e;
        for p in novos {
            self.redstone.notify_chest_inventory(&self.world, p);
        }
    }
    fn efeitos_prata(&mut self, edits: &[IVec3]) {
        self.fluids
            .notify_external_voxel_light(&mut self.world, edits);
        self.queue_affected_many(edits);
        for &p in edits {
            self.fluids.notify(p);
            self.redstone.notify(p);
            self.particles.burst_break(p, crate::texture::TILE_STONE);
            self.play_at_block(
                Sound::BlockBreak(material_for_block(crate::block::STONE)),
                p,
            );
        }
    }
    pub(super) fn tick_masmorra(&mut self, dt: f32, alvo: bool) {
        if self.world.dimension != Dimension::Overworld {
            return;
        }
        let e = &mut self.world.masmorra;
        e.tempo += dt;
        if e.tempo < 0.25 {
            return;
        }
        e.tempo = (e.tempo - 0.25).min(0.25);
        let mut e = std::mem::take(e);
        let pos = self.player.pos;
        let ativo = alvo && self.settings.difficulty != crate::shell::Difficulty::Peaceful;
        if ativo {
            e.ondas(&self.world, pos, &mut self.mobs);
            for (p, _) in e
                .vizinhos(pos.block_pos())
                .filter(|(p, _)| m::Gerador::ativo(&self.world, *p, pos))
                .take(4)
            {
                let c = Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.6, p.z as f32 + 0.5);
                self.particles
                    .spawn_burst(c, crate::texture::TILE_LAVA, 4, 1.1, -1.5, 0.45);
            }
        }
        let (dano, edits) = e.mover(&mut self.world, pos, ativo);
        self.world.masmorra = e;
        if dano > 0. {
            self.survival.damage_reduced(dano, &self.items);
        }
        self.efeitos_prata(&edits);
    }
    fn ferir_prata(&mut self, i: usize, dano: f32) {
        let mut e = std::mem::take(&mut self.world.masmorra);
        let pos = e.peixes[i].pos;
        let edits = e.ferir(&mut self.world, i, dano);
        self.world.masmorra = e;
        self.particles
            .burst_hit(pos, crate::texture::TILE_IRON_BLOCK);
        self.efeitos_prata(&edits);
    }
    pub(super) fn golpe_prata(&mut self, o: Vec3, d: Vec3) -> bool {
        let Some((i, t)) = self.world.masmorra.alvo(o, d, 3.8) else {
            return false;
        };
        if raycast(&self.world, o, d, t).is_some() || nearest_mob_hit(&self.mobs, o, d, t).is_some()
        {
            return false;
        }
        self.breaking.reset();
        if self.attack_cooldown <= 0. {
            self.attack_cooldown = 0.4;
            let dano = attack_damage(self.held_stack(), &self.items)
                + self.survival.effects.attack_bonus();
            self.ferir_prata(
                i,
                if self.survival.mode.is_creative() {
                    100.
                } else {
                    dano
                },
            );
            if self.survival.mode == GameMode::Survival {
                crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
            }
        }
        true
    }
    pub(super) fn flecha_prata(&mut self, o: Vec3, f: Vec3, dano: f32) -> bool {
        let v = f - o;
        if v.length() < 0.0001 {
            return false;
        }
        if let Some((i, _)) = self.world.masmorra.alvo(o, v.normalized(), v.length()) {
            self.ferir_prata(i, dano);
            return true;
        }
        false
    }
    pub(super) fn modelo_masmorra(&self, out: &mut Vec<GpuVertex>, time: f32) {
        let e = &self.world.masmorra;
        for (p, g) in e
            .vizinhos(self.player.pos.block_pos())
            .filter(|(p, _)| self.world.get_block(*p) == m::GERADOR)
            .take(8)
        {
            let mut partes =
                crate::mob_model::mob_parts(g.tipo, &crate::mob_model::MobModelParams::idle());
            for parte in &mut partes {
                parte.min = parte.min * 0.32;
                parte.max = parte.max * 0.32;
                parte.pivot = parte.pivot * 0.32;
            }
            let c = Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.17, p.z as f32 + 0.5);
            self.boss_vertices(out, &partes, c, time * 2., [1.; 3], [0.1, 0.85]);
        }
        for g in &e.peixes {
            let v = self.player.pos - g.pos;
            if v.length() < 40. && self.world.is_resident(g.pos.block_pos()) {
                self.boss_vertices(
                    out,
                    &crate::mob_model::peixe_prata(time),
                    g.pos,
                    v.x.atan2(v.z),
                    [0.7, 0.76, 0.81],
                    self.light_at(g.pos),
                );
            }
        }
    }
}

#[test]
fn masmorra_app_ondas_grade_luz_e_peixe() {
    let mut a = App::build(AudioEngine::silent_for_test);
    a.world = World::new(7);
    let mut ch = crate::chunk::Chunk::new(ChunkPos::new(0, 0));
    let p = IVec3::new(8, 56, 8);
    let s = m::Sala::nova(7, p);
    s.construir(&mut ch);
    a.world.insert_chunk(ch);
    a.player = Player::new(Vec3::new(8.5, 56., 10.5));
    a.survival = crate::survival::SurvivalState::new();
    a.survival.mode = GameMode::Survival;
    a.settings.difficulty = crate::shell::Difficulty::Normal;
    a.visitar_masmorra();
    assert_eq!(a.chests.len(), s.baus.into_iter().flatten().count());
    let mut out = vec![];
    a.modelo_masmorra(&mut out, 0.2);
    assert!(!out.is_empty());
    for _ in 0..10 {
        a.tick_masmorra(0.25, true);
    }
    assert!(a.mobs.iter().any(|m| m.de_gerador));
    a.world
        .set_block(p + IVec3::new(1, 0, 0), crate::block::TORCH);
    let antes = a.world.masmorra.geradores.clone();
    for _ in 0..10 {
        a.tick_masmorra(0.25, true);
    }
    assert_eq!(a.world.masmorra.geradores, antes);
    let q = p + IVec3::new(s.raio, 0, 0);
    a.world.set_block_quiet(q, crate::block::AIR);
    a.world.masmorra.liberar(q);
    a.ferir_prata(0, 1.);
    assert!(a.world.masmorra.peixes.len() > 1);
}

#[test]
fn masmorra_app_salva_os_quatro_tipos_sem_duplicar() {
    let mut a = App::build(AudioEngine::silent_for_test);
    a.world = World::new(7);
    a.base_seed = 7;
    a.screen = ShellScreen::Playing;
    a.eco = None;
    a.survival = SurvivalState::new();
    a.player = Player::new(Vec3::new(8.5, 56., 10.5));
    let p = IVec3::new(8, 56, 8);
    let mut ch = crate::chunk::Chunk::new(ChunkPos::new(0, 0));
    m::Sala::nova(7, p).construir(&mut ch);
    ch.edited = true;
    a.world.insert_chunk(ch);
    a.visitar_masmorra();
    a.mobs.clear();
    for (i, tipo) in m::TIPOS.into_iter().enumerate() {
        let mut mob = Mob::new(
            tipo,
            Vec3::new(6.5 + i as f32, 56., 7.5),
            301 + 2 * i as u64,
        );
        mob.de_gerador = true;
        mob.health = 5.;
        a.mobs.push(mob);
    }
    let pasta = std::env::temp_dir().join(format!(
        "astra-masmorra-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let entrada =
        crate::shell::create_world_entry(&pasta, "Teste das brasas", 7, GameMode::Survival.name())
            .unwrap();
    let path = entrada.save_path.clone();
    a.current_world = Some(entrada);
    assert!(a.save_game(), "{}", a.error_message);
    let mut b = App::build(AudioEngine::silent_for_test);
    b.load_save_in_preview_scope(&path, None).unwrap();
    assert_eq!(b.world.masmorra.geradores, a.world.masmorra.geradores);
    assert_eq!(b.chests.len(), a.chests.len());
    for mob in &a.mobs {
        assert_eq!(
            b.mobs
                .iter()
                .filter(|m| m.id == mob.id && m.kind == mob.kind && m.health == 5.)
                .count(),
            1
        );
    }
    std::fs::remove_dir_all(pasta).unwrap();
}
