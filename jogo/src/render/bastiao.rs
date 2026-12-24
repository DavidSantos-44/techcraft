use super::*;
use crate::bastiao::{self as b, Tipo::*};
impl App {
    pub(super) fn ativar_bastiao(&mut self) {
        if self.world.dimension != Dimension::Infernal {
            return;
        }
        let mut e = std::mem::take(&mut self.world.bastiao);
        for t in b::TIPOS {
            if (b::meio(b::centro(self.world.seed, t)) - self.player.pos).length() > 65. {
                continue;
            }
            e.povoar(&self.world, t);
            for p in b::baus(
                &self.world,
                t,
                &mut self.structures,
                &mut self.chests,
                &self.items,
            ) {
                self.redstone.notify_chest_inventory(&self.world, p)
            }
        }
        // Uma amostra por segundo no anel local de geração das árvores carmesim.
        // Quatro grupos de quatro moradores, mais os três javalis dos estábulos.
        // A fauna livre não pode ocupar a cota de um bastião ainda não visitado.
        let reserva = 19usize.saturating_sub(e.visitados.count_ones() as usize);
        if e.animais.len() + reserva < b::LIMITE {
            let p = self.player.pos.block_pos();
            let h = crate::structures::hash_region(
                self.world.seed,
                (p.x, p.z),
                self.start.elapsed().as_secs(),
            );
            let x = p.x + (h % 41) as i32 - 20;
            let z = p.z + ((h >> 8) % 41) as i32 - 20;
            let y = crate::generation::infernal_floor_height(self.world.seed, x, z);
            let margem = b::meio(IVec3::new(x, crate::generation::INFERNAL_LAVA_LEVEL + 1, z));
            if h % 4 == 0
                && b::sobre_lava(&self.world, margem)
                && self.world.get_block(margem.block_pos()).is_air()
                && !e.animais.iter().any(|a| (a.pos - margem).length() < 12.)
            {
                e.animais.push(b::Animal::novo(Montaria, margem));
            } else {
                let q = IVec3::new(x, y + 1, z);
                let pos = b::meio(q);
                if (pos - self.player.pos).length() > 10.
                    && self.world.is_resident(q)
                    && self.world.get_block(q).is_air()
                    && self.world.is_solid(IVec3::new(x, y, z))
                    && !e.animais.iter().any(|a| (a.pos - pos).length() < 12.)
                {
                    let arvore = (-5..=5).any(|i| {
                        (-5..=5).any(|j| {
                            let g = crate::generation::infernal_floor_height(
                                self.world.seed,
                                x + i,
                                z + j,
                            );
                            self.world.get_block(IVec3::new(x + i, g + 1, z + j))
                                == crate::block::CRIMSON_STEM
                        })
                    });
                    if arvore {
                        e.animais.push(b::Animal::novo(
                            if h % 5 == 0 { Filhote } else { Javali },
                            pos,
                        ))
                    }
                }
            }
        }
        self.world.bastiao = e;
    }
    pub(super) fn tick_bastiao(&mut self, dt: f32, alvo: bool) {
        let e = &mut self.world.bastiao;
        e.acumulado += dt.min(0.25);
        if e.acumulado < 0.1 {
            return;
        }
        e.acumulado -= 0.1;
        let mut estado = std::mem::take(&mut self.world.bastiao);
        self.recolher_ouro(&mut estado);
        let ouro = self
            .survival
            .armor
            .iter()
            .flatten()
            .any(|s| s.item == b::BOTAS);
        let eventos = estado.passo(&self.world, self.player.pos, ouro, alvo, &mut self.mobs);
        self.world.bastiao = estado;
        self.mobs.extend(eventos.novos);
        for (dano, impulso) in eventos.golpes {
            self.survival.damage_reduced(dano, &self.items);
            if impulso != Vec3::ZERO {
                self.player.knockback = impulso
            }
            self.audio.play(Sound::MobAmbient(MobVoice::Pig), 0.6);
        }
        for (p, id, n) in eventos.itens {
            self.drops.push(DroppedItem::new(
                ItemStack::new(&self.items, id, n),
                p + Vec3::new(0., 1., 0.),
                (self.player.pos - p).normalized() * 3. + Vec3::new(0., 2., 0.),
            ));
            self.play_at_block(Sound::Xp, p.block_pos());
        }
    }
    fn mirar_bastiao(&self, o: Vec3, d: Vec3, max: f32) -> Option<usize> {
        let (i, t) = self
            .world
            .bastiao
            .animais
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != self.world.bastiao.montado)
            .filter_map(|(i, a)| crate::endgame::ray_hit_aabb(a.caixa(), o, d, max).map(|t| (i, t)))
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        if raycast(&self.world, o, d, t).is_some() {
            return None;
        }
        Some(i)
    }
    // Só examina uma janela dos drops. O lingote continua no mundo até o contato.
    fn recolher_ouro(&mut self, e: &mut b::Estado) {
        if self.drops.is_empty() || e.animais.is_empty() {
            return;
        }
        let n = self.drops.len().min(12);
        for _ in 0..n {
            if self.drops.is_empty() {
                break;
            }
            let i = e.cursor % self.drops.len();
            e.cursor = i + 1;
            let d = &mut self.drops[i];
            if d.stack.item != crate::item::ITEM_GOLD_INGOT
                || d.age < 0.15
                || (d.pos - self.player.pos).length() > 48.
            {
                continue;
            }
            for a in &mut e.animais {
                let v = a.pos + Vec3::new(0., 0.75, 0.) - d.pos;
                if a.tipo == Comum
                    && v.length() < 2.6
                    && raycast(&self.world, d.pos, v.normalized(), v.length()).is_none()
                    && a.receber()
                {
                    d.stack.count -= 1;
                    if d.stack.count == 0 {
                        self.drops.swap_remove(i);
                        e.cursor = i;
                    }
                    break;
                }
            }
        }
    }
    pub(super) fn selar_bastiao(&mut self, o: Vec3, d: Vec3) -> bool {
        let Some(i) = self.mirar_bastiao(o, d, 4.) else {
            return false;
        };
        let sela = self
            .held_stack()
            .is_some_and(|s| s.item == crate::item::ITEM_SADDLE);
        let a = &mut self.world.bastiao.animais[i];
        if a.tipo != Montaria {
            return false;
        }
        if a.sela {
            self.world.bastiao.montado = Some(i)
        } else if sela && a.selar() && !self.survival.mode.is_creative() {
            let inv = &mut self.survival.inventory;
            inv.consume_from(inv.selected, 1);
        }
        true
    }
    pub(super) fn guiar_bastiao(&mut self, d: Vec3, descer: bool, dt: f32) -> bool {
        let Some(i) = self.world.bastiao.montado else {
            return false;
        };
        if descer || self.survival.is_dead() || i >= self.world.bastiao.animais.len() {
            self.world.bastiao.montado = None;
            return false;
        }
        let mut a = self.world.bastiao.animais[i].clone();
        a.guiar(
            &self.world,
            d,
            self.held_stack().is_some_and(|s| s.item == b::VARA),
            dt,
        );
        self.player.pos = a.pos + Vec3::new(0., 1.12, 0.);
        self.player.vel = Vec3::ZERO;
        self.fall_peak_y = self.player.pos.y;
        self.world.bastiao.animais[i] = a;
        true
    }
    pub(super) fn travessia_bastiao(&mut self, d: Dimension, chegada: Vec3) {
        let vagas = b::LIMITE - self.inactive_mut(d).world.bastiao.animais.len();
        let mut grupo = Vec::new();
        let w = &self.world;
        for (i, a) in w.bastiao.animais.iter().enumerate() {
            if grupo.len() < vagas
                && (a.pos - self.player.pos).length() < 3.
                && crate::dimension::player_in_portal(w, a.pos)
            {
                grupo.push(i)
            }
        }
        for i in grupo.into_iter().rev() {
            let mut a = self.world.bastiao.animais.remove(i);
            a.pos = chegada;
            self.inactive_mut(d).world.bastiao.animais.push(a);
        }
    }
    pub(super) fn atacar_bastiao(&mut self, o: Vec3, d: Vec3) -> bool {
        let Some(i) = self.mirar_bastiao(o, d, 4.) else {
            return false;
        };
        if self.attack_cooldown <= 0. {
            self.attack_cooldown = 0.45;
            let dano = if self.survival.mode.is_creative() {
                100.
            } else {
                attack_damage(self.held_stack(), &self.items) + self.survival.effects.attack_bonus()
            };
            self.ferir_bastiao(i, dano);
            if !self.survival.mode.is_creative() {
                crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
            }
            self.breaking.reset();
        }
        true
    }
    pub(super) fn flecha_bastiao(&mut self, o: Vec3, f: Vec3, dano: f32, espectral: bool) -> bool {
        let d = f - o;
        if d.length() < 0.001 {
            return false;
        }
        let Some(i) = self.mirar_bastiao(o, d.normalized(), d.length()) else {
            return false;
        };
        if espectral {
            self.world.bastiao.animais[i].brilho = 100;
        }
        self.ferir_bastiao(i, dano);
        true
    }
    fn ferir_bastiao(&mut self, i: usize, dano: f32) {
        let e = &mut self.world.bastiao;
        let a = &mut e.animais[i];
        a.vida -= dano;
        let (pos, t, morreu, sela) = (a.pos, a.tipo, a.vida <= 0., a.sela);
        if matches!(t, Comum | Bruto) {
            e.alarme(pos)
        }
        if morreu {
            e.animais.remove(i);
            e.montado = e.montado.map(|m| if m > i { m - 1 } else { m });
            let h = e.rolar(self.world.seed);
            let mut soltar = |id, n| {
                self.drops.push(DroppedItem::new(
                    ItemStack::new(&self.items, id, n),
                    pos,
                    Vec3::new(0., 2., 0.),
                ))
            };
            match t {
                Bruto if h % 100 < 9 => soltar(b::MACHADO, 1),
                Javali => {
                    soltar(crate::item::ITEM_RAW_PORK, 2 + (h % 3) as u8);
                    soltar(crate::item::ITEM_LEATHER, 1)
                }
                Montaria => {
                    soltar(crate::item::ITEM_STRING, 2 + (h % 4) as u8);
                    if sela {
                        soltar(crate::item::ITEM_SADDLE, 1)
                    }
                }
                _ => {}
            }
        }
        self.particles.burst_hit(pos, b::tile(3));
        self.play_at_block(Sound::MobAmbient(MobVoice::Pig), pos.block_pos());
    }
    pub(super) fn desenhar_bastiao(&self, out: &mut Vec<GpuVertex>, time: f32) {
        for a in &self.world.bastiao.animais {
            if (a.pos - self.player.pos).length() > 48.
                || !self.world.is_resident(a.pos.block_pos())
            {
                continue;
            }
            let mut p = crate::mob_model::MobModelParams::idle();
            p.pose.leg_l = (time * 6.).sin() * 0.22;
            p.pose.leg_r = -p.pose.leg_l;
            let mut partes = crate::mob_model::mob_parts(
                if matches!(a.tipo, Bruto | Comum) {
                    MobKind::PigZombie
                } else {
                    MobKind::Pig
                },
                &p,
            );
            let (escala, cor) = match a.tipo {
                Bruto => (1.12, [1., 0.58, 0.28]),
                Comum => (1., [1., 0.88, 0.7]),
                Montaria => (1.18, [1., 0.38, 0.22]),
                Zumbi => (1.35, [0.46, 0.85, 0.53]),
                Filhote => (0.65, [0.8, 0.48, 0.32]),
                Javali => (1.35, [0.67, 0.37, 0.24]),
            };
            crate::mob_model::adornos_bastiao(&mut partes, a);
            for parte in &mut partes {
                parte.min = parte.min * escala;
                parte.max = parte.max * escala;
                parte.pivot = parte.pivot * escala
            }
            let tremor = if a.tipo == Montaria && !b::sobre_lava(&self.world, a.pos) {
                (time * 44.).sin() * 0.05
            } else {
                0.
            };
            self.boss_vertices(
                out,
                &partes,
                a.pos + Vec3::new(tremor, 0., 0.),
                a.yaw,
                cor,
                if a.brilho > 0 {
                    [1., 1.]
                } else {
                    self.light_at(a.pos)
                },
            );
        }
    }
}

#[test]
fn bastiao_app_ouro_jogado_e_sela() {
    use crate::chunk::{Chunk, ChunkPos};
    let mut app = App::build(AudioEngine::silent_for_test);
    app.world = World::new_dimension(7, Dimension::Infernal);
    let mut ch = Chunk::new(ChunkPos::new(0, 0));
    for x in 0..16 {
        for z in 0..16 {
            ch.set(x, 30, z, crate::block::STONE);
        }
    }
    app.world.insert_chunk(ch);
    app.player = Player::new(Vec3::new(8.5, 31., 10.5));
    app.survival = crate::survival::SurvivalState::new();
    app.survival.mode = GameMode::Survival;
    app.survival.inventory.selected = 0;
    app.survival.inventory.slots[0] =
        Some(ItemStack::new(&app.items, crate::item::ITEM_GOLD_INGOT, 2));
    app.survival.armor[3] = Some(ItemStack::new(&app.items, b::BOTAS, 1));
    app.world
        .bastiao
        .animais
        .push(b::Animal::novo(Comum, Vec3::new(8.5, 31., 6.5)));
    app.drop_selected(false);
    assert_eq!(app.held_stack().unwrap().count, 1);
    assert_eq!(app.drops.len(), 1);
    for _ in 0..20 {
        update_drops(
            &mut app.drops,
            &app.world,
            app.player.pos,
            &mut app.survival.inventory,
            &app.items,
            0.05,
        );
        app.tick_bastiao(0.05, true);
    }
    assert!(app.drops.is_empty());
    assert!(app.world.bastiao.animais[0].troca > 0);
    for _ in 0..60 {
        app.tick_bastiao(0.1, true)
    }
    assert_eq!(app.drops.len(), 1);
    assert_ne!(app.drops[0].stack.item, crate::item::ITEM_GOLD_INGOT);
    app.world.bastiao.animais[0] = b::Animal::novo(Montaria, Vec3::new(8.5, 31., 8.5));
    app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, crate::item::ITEM_SADDLE, 1));
    app.player.pitch = -0.42;
    app.use_right(true);
    assert!(app.world.bastiao.animais[0].sela);
    app.use_right(true);
    assert_eq!(app.world.bastiao.montado, Some(0));
    app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, b::VARA, 1));
    assert!(app.guiar_bastiao(Vec3::new(0., 0., -1.), false, 0.1));
    assert!(app.player.pos.z < 8.5);
    assert!(!app.guiar_bastiao(Vec3::ZERO, true, 0.1));
}
