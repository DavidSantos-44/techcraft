use super::*;
use crate::cidade_ancestral::{self as cidade, guardiao::Ataque, Evento, Retorno};
use crate::note_block::Instrument;
impl App {
    fn efeitos_cidade(&mut self, r: Retorno) {
        for p in r.mudou {
            self.redstone.notify(p);
        }
        if let Some(p) = r.som {
            self.particles.burst_hit(cidade::meio(p), cidade::tile(1));
            self.play_at_block(Sound::NoteBlock(Instrument::Bell, 17), p);
        }
        if let Some(p) = r.grito {
            self.particles
                .spawn_burst(cidade::meio(p), cidade::tile(2), 18, 1.6, 0., 0.8);
            self.play_at_block(Sound::NoteBlock(Instrument::Didgeridoo, 4), p);
            self.play_at_block(Sound::NoteBlock(Instrument::Flute, 22), p);
        }
        if r.surgir {
            self.audio
                .play(Sound::NoteBlock(Instrument::BaseDrum, 2), 1.);
        }
        if let Some(a) = r.ataque {
            self.resonance.get_mut().attack(a,self.start.elapsed().as_secs_f32(),self.player.eye());
            match a {
                Ataque::Golpe => {
                    self.survival.damage_reduced(30., &self.items);
                }
                Ataque::Sonico => {
                    self.survival.damage(10.);
                    if let Some(g) = &self.world.cidade.guardiao {
                        let inicio = g.pos + Vec3::new(0., 2., 0.);
                        for i in 1..16 {
                            let p = inicio + (self.player.eye() - inicio) * (i as f32 / 16.);
                            self.particles
                                .spawn_burst(p, cidade::tile(6), 3, 0.55, 0., 0.36);
                        }
                        self.player.knockback = (self.player.pos - g.pos).normalized() * 9.;
                    }
                }
            }
            self.audio
                .play(Sound::NoteBlock(Instrument::BaseDrum, 6), 1.);
        }
    }
    pub(super) fn vibracao(&mut self, pos: IVec3, tipo: Evento) {
        if self.world.dimension != crate::dimension::Dimension::Overworld
            || self.survival.mode != GameMode::Survival
        {
            return;
        }
        self.world.cidade.alvo_ultimo=Some(self.player.pos);
        let nivel = self.survival.armor[3].map_or(0, |b| {
            b.enchants.level(crate::enchant::Enchantment::PassoVelado)
        });
        let r = cidade::publicar(
            &mut self.world,
            pos,
            tipo,
            self.player.pos,
            self.player.sneaking,
            nivel,
        );
        self.efeitos_cidade(r)
    }
    pub(super) fn ativar_gritador(&mut self, p: IVec3) {
        self.world.cidade.alvo_ultimo=(self.survival.mode==GameMode::Survival).then_some(self.player.pos);
        let mut r = Retorno::default();
        cidade::gritar(&mut self.world, p, self.player.pos, &mut r);
        self.efeitos_cidade(r)
    }
    pub(super) fn tick_cidade(&mut self, dt: f32, alvo: bool) {
        if self.world.dimension != crate::dimension::Dimension::Overworld {
            return;
        }
        let antes = self.world.cidade.ambiente;
        let r = cidade::avancar(&mut self.world, alvo.then_some(self.player.pos), dt);
        self.efeitos_cidade(r);
        let agora = self.world.cidade.ambiente;
        if antes == agora {
            return;
        }
        if agora % 4 == 0 {
            for pulso in &self.world.cidade.pulsos {
                if pulso.ticks > 10 && self.world.is_resident(pulso.pos) {
                    self.particles.spawn_burst(
                        cidade::meio(pulso.pos) + Vec3::new(0., 0.65, 0.),
                        cidade::tile(1),
                        2,
                        0.5,
                        -0.5,
                        0.22,
                    );
                }
            }
        }
        if agora % 10 == 0
            && self.world.cidade_qa_em(self.player.pos.block_pos())
            && cidade::ruinas::trevas_profundas(self.world.seed, self.player.pos.block_pos())
        {
            let angulo = agora as f32 * 0.39;
            let p =
                self.player.eye() + Vec3::new(angulo.cos() * 3., angulo.sin(), angulo.sin() * 3.);
            self.particles
                .spawn_burst(p, cidade::tile(0), 3, 0.2, -0.1, 1.);
            if agora % 160 == 0 {
                self.audio.play(Sound::NoteBlock(Instrument::Bass, 2), 0.15);
            }
        }
    }
    pub(super) fn atacar_guardiao(&mut self, eye: Vec3, dir: Vec3) -> bool {
        let Some(g) = self.world.cidade.guardiao.as_ref() else {
            return false;
        };
        let Some(d) = crate::endgame::ray_hit_aabb(g.caixa(), eye, dir, 3.8) else {
            return false;
        };
        if raycast(&self.world, eye, dir, 4.).is_some_and(|h| h.distance < d)
            || nearest_mob_hit(&self.mobs, eye, dir, 3.8).is_some_and(|(_, m)| m < d)
        {
            return false;
        }
        if self.attack_cooldown > 0. {
            return true;
        }
        let dano = if self.survival.mode.is_creative() {
            500.
        } else {
            attack_damage(self.held_stack(), &self.items) + self.survival.effects.attack_bonus()
        };
        self.attack_cooldown = 0.4;
        self.breaking.reset();
        self.ferir_guardiao(dano, self.player.pos);
        if !self.survival.mode.is_creative() {
            crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
        }
        self.particles.burst_hit(eye + dir * d, cidade::tile(7));
        true
    }
    pub(super) fn flecha_guardiao(&mut self, origem: Vec3, fim: Vec3, dano: f32) -> bool {
        let Some(g) = &self.world.cidade.guardiao else {
            return false;
        };
        let delta = fim - origem;
        if delta.length() < 0.0001 {
            return false;
        }
        let Some(dist) =
            crate::endgame::ray_hit_aabb(g.caixa(), origem, delta.normalized(), delta.length())
        else {
            return false;
        };
        let onde = origem + delta.normalized() * dist;
        self.ferir_guardiao(dano, onde);
        self.vibracao(onde.block_pos(), Evento::Impacto);
        true
    }
    fn ferir_guardiao(&mut self, dano: f32, origem: Vec3) {
        let Some(g) = self.world.cidade.guardiao.as_mut() else {
            return;
        };
        let pos = g.pos;
        if g.ferir(dano, origem) {
            self.resonance.get_mut().die(g,self.start.elapsed().as_secs_f32());
            self.world.cidade.guardiao = None;
            let item = cidade::ITEM_CATALISADOR;
            self.drops.push(DroppedItem::new(
                ItemStack::new(&self.items, item, 1),
                pos,
                Vec3::new(0., 2., 0.),
            ));
        }
    }
}

// Lido uma única vez. A configuração da base não expõe intensidade de trevas.
pub(super) fn intensidade() -> f32 {
    static VALOR: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *VALOR.get_or_init(|| {
        std::env::var("TECHCRAFT_INTENSIDADE_TREVAS")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(1.)
            .clamp(0., 1.)
    })
}

#[test]
fn cidade_ancestral_app_golpe_e_grito() {
    use crate::chunk::{Chunk, ChunkPos};
    let mut app = App::build(AudioEngine::silent_for_test);
    app.world = World::new(7);
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(x, 30, z, crate::block::STONE);
        }
    }
    app.world.insert_chunk(chunk);
    app.survival = crate::survival::SurvivalState::new();
    app.survival.mode = crate::survival::GameMode::Survival;
    app.player = Player::new(Vec3::new(8.5, 31., 8.5));
    let mut g = cidade::guardiao::Guardiao::nascer(&app.world, IVec3::new(6, 31, 5)).unwrap();
    g.emergindo = 0;
    g.vida = 1.;
    app.world.cidade.guardiao = Some(g);
    app.mouse_left = true;
    app.grabbed = true;
    app.ui_open = false;
    app.attack_cooldown = 0.;
    app.break_tick(0.05);
    assert!(app.world.cidade.guardiao.is_none());
    assert!(app
        .drops
        .iter()
        .any(|d| d.stack.item == cidade::ITEM_CATALISADOR));
    app.mouse_left = false;
    app.world
        .set_block_quiet(IVec3::new(8, 32, 6), cidade::GRITADOR);
    app.use_right(true);
    assert_eq!(app.world.cidade.avisos, 0);
    assert_eq!(app.world.cidade.intervalo,0);
    assert!(app.world.cidade.guardiao.is_none());
    assert!(!app.world.gritador_natural(IVec3::new(8,32,6)));
    let c=cidade::ruinas::centro(app.world.seed,0,0);
    let natural=c+IVec3::new(3,1,9);
    app.world.insert_chunk(crate::generation::generate_cidade_qa_chunk(app.world.seed,ChunkPos::from_world(natural.x,natural.z)));
    app.player.pos=cidade::meio(natural)+Vec3::new(0.,0.,2.);
    for n in 1..=4{
        app.ativar_gritador(natural);
        assert_eq!(app.world.cidade.avisos,n);
        assert!(app.world.cidade.guardiao.is_none());
        for _ in 0..89{app.tick_cidade(0.05,true);}
        assert!(app.world.cidade.guardiao.is_none());
        app.tick_cidade(0.05,true);
        assert_eq!(app.world.cidade.guardiao.is_some(),n==4);
        assert_eq!(app.world.cidade.trevas,260);
        if n<4 {for _ in 0..110{app.tick_cidade(0.05,true);}}
    }
    println!("SCULK_APP_ORIGIN_OK placed=0 natural=4 guardiao=1");
    println!("SCULK_APP_PHASE_OK tick89=0 tick90=1 darkness260=1");
}
