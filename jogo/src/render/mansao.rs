use super::*;
use crate::mansao::{self as mata, Tipo::*};
impl App {
    pub(super) fn ativar_mansao(&mut self) {
        if self.world.dimension != Dimension::Overworld {
            return;
        }
        let mut e = std::mem::take(&mut self.world.mansao);
        let p = self.player.pos;
        let dificuldade = self.settings.difficulty;
        if mata::ondas(dificuldade) > 0 {
            e.povoar(&self.world, &mut self.mobs, p);
            if e.relogio >= 900 && e.relogio % 900 < 10 && self.survival.mode == GameMode::Survival
            {
                e.patrulhar(&self.world, p)
            }
        }
        for q in mata::tesouros(
            &self.world,
            &mut self.structures,
            &mut self.chests,
            &self.items,
        ) {
            self.redstone.notify_chest_inventory(&self.world, q)
        }
        if self.survival.mode == GameMode::Survival || e.invasao.is_some() {
            let antes = (e.invasao.is_some(), e.heroi);
            e.vila(&self.world, p, dificuldade, &mut self.mobs);
            if antes.0 != e.invasao.is_some() {
                self.audio.play(
                    Sound::NoteBlock(
                        crate::note_block::Instrument::Bell,
                        if e.derrota { 3 } else { 14 },
                    ),
                    1.,
                );
            }
            if antes.1 < e.heroi {
                self.audio.play(Sound::LevelUp, 1.)
            }
        }
        self.world.mansao = e;
    }
    pub(super) fn tick_mansao(&mut self, dt: f32, alvo: bool) {
        if self.world.dimension != Dimension::Overworld {
            return;
        }
        let estado = &mut self.world.mansao;
        estado.acumulado += dt.min(0.2);
        if estado.acumulado < 0.1 {
            return;
        }
        estado.acumulado -= 0.1;
        let mut e = std::mem::take(estado);
        let saida = e.passo(
            &self.world,
            self.player.pos,
            alvo && mata::ondas(self.settings.difficulty) > 0,
            &mut self.mobs,
        );
        self.trade_session.heroi = e.heroi > 0;
        self.world.mansao = e;
        if saida.dano > 0. {
            self.survival.damage_reduced(saida.dano, &self.items);
            self.player.knockback = saida.impulso;
        }
        if !saida.flechas.is_empty() {
            self.audio.play(Sound::MobAmbient(MobVoice::Skeleton), 0.6)
        }
        self.endgame.projectiles.extend(saida.flechas);
        for q in saida.impactos {
            self.particles
                .spawn_burst(q, mata::tile(1), 9, 1.5, 0., 0.6);
        }
        for q in saida.quebrar {
            if mata::plantacao(self.world.get_block(q)) {
                self.world.set_block(q, crate::block::AIR);
                self.queue_affected(q);
                self.redstone.notify(q);
                self.fluids.notify(q);
            }
        }
    }
    pub(super) fn sino_mansao(&mut self, o: Vec3, d: Vec3) -> bool {
        let Some(h) = raycast(&self.world, o, d, 5.).filter(|h| h.id == mata::SINO) else {
            return false;
        };
        self.world.mansao.tocar(mata::meio(h.block));
        self.play_at_block(
            Sound::NoteBlock(crate::note_block::Instrument::Bell, 12),
            h.block,
        );
        true
    }
    fn mirar_mansao(&self, o: Vec3, d: Vec3, max: f32) -> Option<usize> {
        let (i, t) = self
            .world
            .mansao
            .guardas
            .iter()
            .enumerate()
            .filter_map(|(i, g)| crate::endgame::ray_hit_aabb(g.caixa(), o, d, max).map(|t| (i, t)))
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        if raycast(&self.world, o, d, t).is_some() {
            return None;
        }
        Some(i)
    }
    fn ferir_mansao(&mut self, i: usize, dano: f32, jogador: bool) {
        let pos = self.world.mansao.guardas[i].pos;
        if let Some((p, id)) = self.world.mansao.ferir(i, dano, jogador) {
            self.drops.push(DroppedItem::new(
                ItemStack::new(&self.items, id, 1),
                p,
                Vec3::new(0., 2., 0.),
            ));
        }
        self.particles.burst_hit(pos, mata::tile(1));
        self.play_at_block(Sound::MobAmbient(MobVoice::Villager), pos.block_pos());
    }
    pub(super) fn golpe_mansao(&mut self, o: Vec3, d: Vec3) -> bool {
        let Some(i) = self.mirar_mansao(o, d, 4.) else {
            return false;
        };
        if self.attack_cooldown <= 0. {
            let criativo = self.survival.mode.is_creative();
            self.attack_cooldown = 0.4;
            self.breaking.reset();
            let dano = if criativo {
                100.
            } else {
                attack_damage(self.held_stack(), &self.items) + self.survival.effects.attack_bonus()
            };
            self.ferir_mansao(i, dano, true);
            if !criativo {
                crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
            }
        }
        true
    }
    pub(super) fn flecha_mansao(&mut self, o: Vec3, f: Vec3, dano: f32, jogador: bool) -> bool {
        let v = f - o;
        if v.length() < 0.001 {
            return false;
        }
        let Some(i) = self.mirar_mansao(o, v.normalized(), v.length()) else {
            return false;
        };
        self.ferir_mansao(i, dano, jogador);
        true
    }
    pub(super) fn modelo_mansao(&self, out: &mut Vec<GpuVertex>, time: f32) {
        for g in &self.world.mansao.guardas {
            if (g.pos - self.player.pos).length() > 64.
                || !self.world.is_resident(g.pos.block_pos())
            {
                continue;
            }
            let cor = if g.brilho > 0 {
                [2., 1.7, 0.45]
            } else {
                match g.tipo {
                    Besteiro => [0.56, 0.73, 0.83],
                    Invocador => [0.55, 0.37, 0.8],
                    Vingador => [0.94, 0.49, 0.46],
                    Devastador => [0.76, 0.71, 0.81],
                    Espirito => [0.7, 1., 1.6],
                }
            };
            let luz = if g.brilho > 0 || g.tipo == Espirito {
                [1.; 2]
            } else {
                self.light_at(g.pos)
            };
            self.boss_vertices(
                out,
                &crate::mob_model::equipe_mansao(g, time),
                g.pos,
                g.yaw,
                cor,
                luz,
            );
        }
        for &(p, t) in &self.world.mansao.presas {
            let h = 0.15 + 0.9 / t.max(1) as f32;
            self.boss_vertices(
                out,
                &crate::mob_model::presas_mansao(h),
                p,
                0.,
                [1.; 3],
                [1.; 2],
            );
        }
    }
}

#[test]
fn mansao_app_capitao_sino_e_totem() {
    use crate::chunk::{Chunk, ChunkPos};
    let mut app = App::build(AudioEngine::silent_for_test);
    app.world = World::new(1000);
    let mut ch = Chunk::new(ChunkPos::new(0, 0));
    for x in 0..16 {
        for z in 0..16 {
            ch.set(x, 30, z, crate::block::STONE);
        }
    }
    app.world.insert_chunk(ch);
    app.player = Player::new(Vec3::new(8.5, 31., 9.5));
    app.survival = crate::survival::SurvivalState::new();
    app.survival.mode = GameMode::Survival;
    let mut g = mata::Guarda::novo(Besteiro, Vec3::new(8.5, 31., 7.5));
    g.capitao = true;
    g.vida = 1.;
    app.world.mansao.guardas.push(g);
    app.grabbed = true;
    app.ui_open = false;
    app.mouse_left = true;
    app.attack_cooldown = 0.;
    app.break_tick(0.05);
    assert_eq!(app.world.mansao.pressagio, 60000);
    app.mouse_left = false;
    app.world.set_block_quiet(IVec3::new(8, 32, 7), mata::SINO);
    app.world
        .mansao
        .guardas
        .push(mata::Guarda::novo(Invocador, Vec3::new(8.5, 31., 5.5)));
    app.use_right(true);
    assert_eq!(app.world.mansao.guardas[0].brilho, 60);
    app.world
        .set_block_quiet(IVec3::new(8, 32, 7), crate::block::AIR);
    assert!(app.flecha_mansao(
        app.player.eye(),
        app.player.eye() + app.player.look_dir() * 5.,
        50.,
        true
    ));
    assert!(app.drops.iter().any(|d| d.stack.item == mata::TOTEM));
}

#[test]
fn mansao_app_onda_preserva_bruxa_da_base() {
    let mut w = World::new(1000);
    let centro = crate::village::village_center(1000, (0, 0)).unwrap();
    let pos = mata::meio(centro + IVec3::new(0, 1, 0));
    let bruxa = crate::mobs::Mob::new(MobKind::Witch, pos, 715);
    let id = bruxa.id;
    assert!(w.set_witch_records(&crate::witch::snapshot(&[bruxa])));
    w.mansao.invasao = Some(mata::Invasao {
        centro,
        onda: 2,
        total: 5,
        espera: 3,
        bruxa: Some(id),
        inicial: 4,
    });
    let mut carregado = crate::save::world_from_bytes(&crate::save::world_to_bytes(&w)).unwrap();
    let mut mobs = vec![];
    assert!(crate::witch::restore(
        &mut mobs,
        &carregado.take_witch_records()
    ));
    assert_eq!(mobs.len(), 1);
    assert_eq!(mobs[0].kind, MobKind::Witch);
    assert_eq!(carregado.mansao.invasao.unwrap().bruxa, Some(mobs[0].id));
}
