use super::*;
use crate::{enchant::Enchantment as Enc, oceano as mar, raycast::raycast_solid};
impl App {
    pub(super) fn ativar_oceano(&mut self) {
        if self.world.dimension != Dimension::Overworld {
            return;
        }
        let Some(p) = mar::disponivel(self.world.seed) else {
            return;
        };
        let q = self.player.pos.block_pos();
        if (p.centro.x - q.x).abs() > 96 || (p.centro.z - q.z).abs() > 96 {
            return;
        }
        if self.world.oceano.visitado
            || self.world.get_block(p.em(3, 0, 3)) == mar::LUZ
            || self.world.get_block(p.em(-3, 0, 3)) == mar::LUZ
        {
            self.world.oceano.ativar(p)
        }
        for pos in mar::abastecer(
            &self.world,
            p,
            &mut self.chests,
            &mut self.structures,
            &self.items,
        ) {
            self.redstone.notify_chest_inventory(&self.world, pos);
        }
    }
    pub(super) fn aviso_mar(&self) -> Option<String> {
        if self.world.dimension != Dimension::Overworld {
            return None;
        }
        if self.held_stack().is_some_and(|s| s.item == mar::MAPA) {
            let t = mar::disponivel(self.world.seed)?.tesouro();
            let q = self.player.pos.block_pos();
            return Some(format!(
                "TESOURO  X {}  Z {}   |   VOCE  X {}  Z {}",
                t.x, t.z, q.x, q.z
            ));
        }
        let f = self.world.oceano.fadiga;
        (f > 0).then(|| format!("FADIGA DE MINERACAO  {}s", (f + 9) / 10))
    }
    pub(super) fn tick_oceano(&mut self, dt: f32, ativo: bool) {
        if self.world.dimension != Dimension::Overworld {
            return;
        }
        let e = &mut self.world.oceano;
        e.tempo += dt;
        if e.tempo < 0.1 {
            return;
        }
        e.tempo = (e.tempo - 0.1).min(0.1);
        let mut e = std::mem::take(e);
        let olho = self.player.eye();
        let hostil = ativo && self.settings.difficulty != crate::shell::Difficulty::Peaceful;
        let dano = e.passo(&self.world, olho, hostil);
        if hostil && e.visitado && e.ciclo % 600 == 0 {
            if let Some(p) = mar::disponivel(self.world.seed) {
                e.repor_afogado(p, &self.world, olho);
            }
        }
        if dano > 0. {
            self.survival.damage_reduced(dano, &self.items);
            self.play_at_block(Sound::WaterSplash, olho.block_pos());
        }
        for g in e
            .habitantes
            .iter()
            .filter(|g| g.carga > 0 && (olho - g.pos).length() <= 16.)
            .take(3)
        {
            for i in 1..=8 {
                self.particles.spawn_burst(
                    g.pos + (olho - g.pos) * (i as f32 / 9.),
                    mar::tile(3),
                    1,
                    0.05,
                    0.,
                    0.14,
                );
            }
        }
        self.world.oceano = e;
        self.voo_tridente(olho);
    }
    fn ferir_mar(&mut self, i: usize, dano: f32) {
        let e = &mut self.world.oceano;
        self.particles.burst_hit(e.habitantes[i].pos, mar::tile(1));
        if let Some(g) = e.ferir(i, dano) {
            let sorte =
                crate::structures::hash_region(self.world.seed, (g.id as i32, e.ciclo as i32), 89);
            for id in g.saque(sorte) {
                self.drops.push(DroppedItem::new(
                    ItemStack::new(&self.items, id, 1),
                    g.pos,
                    Vec3::new(0., 2., 0.),
                ));
            }
            self.play_at_block(Sound::WaterSplash, g.pos.block_pos());
        }
    }
    fn bonus(s: Option<ItemStack>) -> f32 {
        s.filter(|s| s.item == mar::TRIDENTE)
            .map_or(0., |s| s.enchants.level(Enc::Empalacao) as f32 * 2.5)
    }
    pub(super) fn golpe_oceano(&mut self, o: Vec3, d: Vec3) -> bool {
        let Some((i, t)) = self.world.oceano.alvo(o, d, 3.8) else {
            return false;
        };
        if raycast_solid(&self.world, o, d, t).is_some()
            || nearest_mob_hit(&self.mobs, o, d, t).is_some()
        {
            return false;
        }
        self.breaking.reset();
        if self.attack_cooldown > 0. {
            return true;
        }
        self.attack_cooldown = 0.45;
        let mut dano = attack_damage(self.held_stack(), &self.items)
            + Self::bonus(self.held_stack())
            + self.survival.effects.attack_bonus();
        if self.survival.mode.is_creative() {
            dano = 100.
        } else {
            if !matches!(self.world.oceano.habitantes[i].tipo, mar::Tipo::Afogado(_)) {
                self.survival.damage_reduced(2., &self.items);
            }
            crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
        }
        self.ferir_mar(i, dano);
        true
    }
    pub(super) fn flecha_oceano(&mut self, o: Vec3, f: Vec3, dano: f32) -> bool {
        let v = f - o;
        if v.length() < 0.0001 {
            return false;
        }
        if let Some((i, _)) = self.world.oceano.alvo(o, v.normalized(), v.length()) {
            self.ferir_mar(i, dano);
            return true;
        }
        false
    }
    pub(super) fn lancar_tridente(&mut self, o: Vec3, d: Vec3) {
        if self.world.dimension != Dimension::Overworld
            || self.world.oceano.lancado.is_some()
            || self.attack_cooldown > 0.
        {
            return;
        }
        let Some(s) = self.held_stack().filter(|s| s.item == mar::TRIDENTE) else {
            return;
        };
        let corrente = s.enchants.level(Enc::Correnteza);
        if corrente > 0 {
            let molhado = crate::fluid::water_contains_point(&self.world, self.player.pos)
                || (self.weather.kind.is_precipitating()
                    && crate::weather::exposed_to_sky(&self.world, o.block_pos())
                    && self.weather.raining_at(crate::biome::biome_at(
                        self.world.seed,
                        o.block_pos().x,
                        o.block_pos().z,
                    )));
            if !molhado || self.player.seated {
                return;
            }
            let impulso = d * (10. + corrente as f32 * 5.);
            self.player.knockback = Vec3::new(impulso.x, 0., impulso.z);
            self.player.vel.y = impulso.y;
            self.attack_cooldown = 0.75;
            if !self.survival.mode.is_creative() {
                crate::survival::damage_held_tool(&mut self.survival, &self.items);
            }
            self.play_at_block(Sound::WaterSplash, o.block_pos());
            return;
        }
        self.attack_cooldown = 0.5;
        if !self.survival.mode.is_creative() {
            crate::survival::damage_held_tool(&mut self.survival, &self.items);
        }
        let inv = &mut self.survival.inventory;
        let Some(s) = inv.slots[inv.selected].take() else {
            return;
        };

        self.world.oceano.lancado = Some((
            s,
            mar::Tiro {
                pos: o,
                passo: d * 2.5,
                restante: if self.survival.mode.is_creative() {
                    20
                } else {
                    16
                },
            },
        ));
        self.play_at_block(Sound::WaterSplash, o.block_pos());
    }
    fn voo_tridente(&mut self, olho: Vec3) {
        let Some((s, mut t)) = self.world.oceano.lancado.take() else {
            return;
        };
        let nivel = s.enchants.level(Enc::Lealdade);
        if t.restante == 0 {
            let v = olho - t.pos;
            let passo = 1. + nivel as f32;
            if v.length() <= passo {
                if let Some(resto) = self.survival.inventory.add(s, &self.items) {
                    self.drops.push(DroppedItem::new(resto, olho, Vec3::ZERO));
                }
                return;
            }
            t.pos = t.pos + v.normalized() * passo;
        } else {
            let dir = t.passo.normalized();
            let max = t.passo.length();
            let bloco = raycast_solid(&self.world, t.pos, dir, max);
            let limite = bloco.map_or(max, |h| h.distance);
            let comum = nearest_mob_hit(&self.mobs, t.pos, dir, limite);
            let marinho = self
                .world
                .oceano
                .alvo(t.pos, dir, comum.map_or(limite, |p| p.1));
            let alvo = marinho
                .map(|(i, _)| self.world.oceano.habitantes[i].pos)
                .or_else(|| comum.map(|(i, _)| self.mobs[i].pos));
            let mut dano = 8.;
            if let Some(pos) = alvo.filter(|p| {
                s.enchants.level(Enc::Canalizacao) > 0
                    && self.weather.kind == WeatherKind::Thunder
                    && crate::weather::exposed_to_sky(&self.world, p.block_pos())
            }) {
                self.weather.flash = 1.;
                self.lightning_pos = Some(pos);
                self.play_at_block(Sound::Thunder, pos.block_pos());
                dano += 5.;
            }
            if let Some((i, _)) = marinho {
                self.ferir_mar(i, dano + Self::bonus(Some(s)));
            } else if let Some((i, _)) = comum {
                if self.mobs[i].hurt_physical(dano, dir) {
                    let m = self.mobs.remove(i);
                    self.mob_loot(m.kind, m.pos, Some(m), true);
                }
            }
            t.restante -= 1;
            if bloco.is_some() || comum.is_some() || marinho.is_some() || t.restante == 0 {
                if self.survival.mode.is_creative() {
                    t.restante = 0;
                    self.world.oceano.lancado = Some((s, t));
                    return;
                }
                if nivel == 0 {
                    self.drops.push(DroppedItem::new(s, t.pos, Vec3::ZERO));
                    return;
                }
                t.restante = 0;
            } else {
                t.pos = t.pos + t.passo;
                t.passo.y -= 0.06;
            }
        }
        self.world.oceano.lancado = Some((s, t));
    }
    pub(super) fn modelo_oceano(&self, out: &mut Vec<GpuVertex>, time: f32) {
        let e = &self.world.oceano;
        for g in &e.habitantes {
            let v = self.player.pos - g.pos;
            if v.length() > 64. || !self.world.is_resident(g.pos.block_pos()) {
                continue;
            }
            let l = self.light_at(g.pos);
            let yaw = v.x.atan2(v.z);
            if let mar::Tipo::Afogado(armado) = g.tipo {
                let partes = crate::mob_model::mob_parts(
                    MobKind::Zombie,
                    &crate::mob_model::MobModelParams::idle(),
                );
                self.boss_vertices(
                    out,
                    &partes,
                    g.pos - Vec3::new(0., 0.9, 0.),
                    yaw,
                    [0.38, 0.95, 0.91],
                    l,
                );
                if armado {
                    push_flat_drop(out, g.pos + Vec3::new(0.4, 0., 0.), yaw, mar::tile(6), l);
                }
            } else {
                self.boss_vertices(
                    out,
                    &crate::mob_model::sentinela_mar(g.tipo == mar::Tipo::Anciao, time),
                    g.pos,
                    yaw,
                    [1.; 3],
                    l,
                );
            }
        }
        for t in e.tiros.iter().chain(e.lancado.as_ref().map(|p| &p.1)) {
            push_flat_drop(out, t.pos, time, mar::tile(6), self.light_at(t.pos));
        }
    }
}
#[test]
fn oceano_app_lealdade_golpe_e_mapa() {
    let mut a = App::build(AudioEngine::silent_for_test);
    a.world = World::new(7);
    let p = mar::plano(7).unwrap();
    let c = ChunkPos::from_world(p.centro.x, p.centro.z);
    let mut ch = crate::chunk::Chunk::new(c);
    mar::gerar(7, &mut ch);
    a.world.insert_chunk(ch);
    a.player = Player::new(Vec3::new(
        p.centro.x as f32 + 0.5,
        p.centro.y as f32 + 7.88,
        p.centro.z as f32 + 3.5,
    ));
    a.player.yaw = 0.;
    a.player.pitch = 0.;
    a.survival = crate::survival::SurvivalState::new();
    a.survival.mode = GameMode::Survival;
    a.ativar_oceano();
    let mut item = ItemStack::new(&a.items, mar::TRIDENTE, 1);
    item.enchants.set(Enc::Lealdade, 3);
    item.enchants.set(Enc::Empalacao, 5);
    a.survival.inventory.slots[0] = Some(item);
    a.survival.inventory.selected = 0;
    a.attack_cooldown = 0.;
    a.use_right(true);
    assert!(a.held_stack().is_none());
    for _ in 0..4 {
        a.tick_oceano(0.1, true);
    }
    assert_eq!(a.held_stack().unwrap().enchants, item.enchants);
    assert_eq!(a.world.oceano.habitantes[0].vida, 59.5);
    a.mouse_left = true;
    a.grabbed = true;
    a.ui_open = false;
    a.attack_cooldown = 0.;
    a.break_tick(0.05);
    assert!(a.world.oceano.habitantes[0].vida < 59.5);
    a.survival.inventory.slots[0] = Some(ItemStack::new(&a.items, mar::MAPA, 1));
    assert!(a.aviso_mar().unwrap().contains(&p.tesouro().x.to_string()));
}

#[test]
fn oceano_app_correnteza_canalizacao_e_recuperacao() {
    let mut a = App::build(AudioEngine::silent_for_test);
    a.world = World::new(7);
    a.world
        .insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0, 0)));
    a.player = Player::new(Vec3::new(8.5, 100., 8.5));
    a.player.pitch = 0.;
    a.player.yaw = 0.;
    a.survival = SurvivalState::new();
    a.survival.mode = GameMode::Survival;
    a.survival.inventory.selected = 0;
    let mut s = ItemStack::new(&a.items, mar::TRIDENTE, 1);
    s.enchants.set(Enc::Correnteza, 3);
    a.survival.inventory.slots[0] = Some(s);
    a.attack_cooldown = 0.;
    a.weather.kind = WeatherKind::Clear;
    a.use_right(true);
    assert_eq!(a.player.knockback, Vec3::ZERO);
    a.world
        .set_block(a.player.pos.block_pos(), crate::block::WATER);
    a.use_right(true);
    assert!(a.player.knockback.z < -10.);
    assert!(a.world.oceano.lancado.is_none());
    assert!(a.held_stack().is_some());
    a.weather.kind = WeatherKind::Thunder;
    a.mobs.clear();
    a.drops.clear();
    a.attack_cooldown = 0.;
    s.enchants.set(Enc::Correnteza, 0);
    s.enchants.set(Enc::Canalizacao, 1);
    a.survival.inventory.slots[0] = Some(s);
    let pos = Vec3::new(8.5, 100., 6.5);
    a.mobs.push(Mob::new(MobKind::Zombie, pos, 17));
    let vida = a.mobs[0].health;
    a.use_right(true);
    a.voo_tridente(a.player.eye());
    assert_eq!(a.lightning_pos, Some(pos));
    assert_eq!(a.mobs[0].health, vida - 13.);
    assert!(a.held_stack().is_none());
    assert_eq!(
        a.drops
            .iter()
            .filter(|d| d.stack.item == mar::TRIDENTE)
            .count(),
        1
    );
}

#[test]
fn oceano_app_salva_lancamento_reabre_e_devolve_uma_vez() {
    let mut a = App::build(AudioEngine::silent_for_test);
    a.world = World::new(7);
    a.base_seed = 7;
    a.screen = ShellScreen::Playing;
    a.eco = None;
    a.survival = SurvivalState::new();
    a.survival.mode = GameMode::Survival;
    let p = mar::plano(7).unwrap();
    let c = ChunkPos::from_world(p.centro.x, p.centro.z);
    let mut ch = crate::chunk::Chunk::new(c);
    mar::gerar(7, &mut ch);
    ch.edited = true;
    a.world.insert_chunk(ch);
    a.player = Player::new(Vec3::new(
        p.centro.x as f32 + 0.5,
        p.centro.y as f32 + 7.88,
        p.centro.z as f32 + 3.5,
    ));
    a.player.pitch = 0.;
    a.player.yaw = 0.;
    a.ativar_oceano();
    a.ferir_mar(0, 100.);
    let mut item = ItemStack::new(&a.items, mar::TRIDENTE, 1);
    item.enchants.set(Enc::Lealdade, 3);
    a.survival.inventory.selected = 0;
    a.survival.inventory.slots[0] = Some(item);
    a.attack_cooldown = 0.;
    a.use_right(true);
    assert!(a.world.oceano.lancado.is_some());
    let pasta = std::env::temp_dir().join(format!(
        "astra-mar-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let entrada =
        crate::shell::create_world_entry(&pasta, "Teste do cais", 7, GameMode::Survival.name())
            .unwrap();
    let path = entrada.save_path.clone();
    a.current_world = Some(entrada);
    assert!(a.save_game(), "{}", a.error_message);
    let mut b = App::build(AudioEngine::silent_for_test);
    b.load_save_in_preview_scope(&path, None).unwrap();
    b.ativar_oceano();
    assert_eq!(
        b.world
            .oceano
            .habitantes
            .iter()
            .filter(|g| g.tipo == mar::Tipo::Anciao)
            .count(),
        2
    );
    assert!(b.world.oceano.lancado.is_some());
    for _ in 0..40 {
        b.voo_tridente(b.player.eye());
    }
    assert_eq!(
        b.survival
            .inventory
            .slots
            .iter()
            .flatten()
            .filter(|s| s.item == mar::TRIDENTE)
            .count(),
        1
    );
    assert!(b.world.oceano.lancado.is_none());
    std::fs::remove_dir_all(pasta).unwrap();
}
