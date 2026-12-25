use super::horses_ui::{draw_horse, HorseDrawPose};
use super::*;
use crate::{cat_qa::PlayerUse, fauna::*, item::*};
use Tipo::*;
impl App {
    pub(super) fn cavalos_do_chunk(&mut self, p: ChunkPos) {
        let n = self.horses.records().len();
        self.horses.spawn_chunk(&self.world, p);
        for h in &self.horses.records()[n..] {
            if h.id % 5 == 0 {
                self.world.fauna.registrar(h.id, Raca::Burro);
            }
        }
    }
    pub(super) fn presente_gato(&mut self) {
        if self.world.fauna.gatos.is_empty() {
            return;
        }
        if let Some(id) = self
            .world
            .fauna
            .presente(self.player.pos, self.farm_rng.next() as u64)
        {
            self.drops.push(DroppedItem::new(
                ItemStack::new(&self.items, id, 1),
                self.player.pos,
                Vec3::new(0., 1., 0.),
            ));
        }
    }
    fn entrada_fauna(&mut self, a: &mut Fauna) {
        let p = self.player.pos.block_pos();
        let h = self
            .world
            .seed
            .wrapping_add(a.ciclo as u64)
            .wrapping_mul(0x9e3779b97f4a7c15);
        let x = p.x + ((h >> 32) % 25) as i32 - 12;
        let z = p.z + ((h >> 48) % 25) as i32 - 12;
        let y = self.world.surface_height(x, z) + 1;
        if y < 2 {
            return;
        }
        let b = crate::biome::biome_at(self.world.seed, x, z);
        if (p.y - y).abs() <= 8 {
            let q = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
            if self.world.get_block(q.block_pos()) != crate::block::AIR {
                return;
            }
            if self.weather.kind == WeatherKind::Thunder
                && h % 9 == 0
                && !a.montarias.iter().any(|m| m.armadilha)
            {
                a.montar(&self.world, &mut self.horses, q, Raca::Esqueleto);
                return;
            }
            if a.gatos.len() < GATOS
                && !a.gatos.iter().any(|g| (g.gato.pos() - q).length() < 20.)
                && crate::village::village_near(self.world.seed, x, z)
                && crate::cat_village::occupied_homes(
                    &self.world,
                    &self.mobs,
                    q.block_pos(),
                    40,
                    |c| self.world.contains_chunk(c),
                ) > 0
            {
                a.gato(&self.world, q.block_pos());
                return;
            }
            let t = if h & 1 == 0 { Papagaio } else { Jaguatirica };
            if habitat(t, b, false, 15)
                && !a
                    .bichos
                    .iter()
                    .any(|v| v.tipo == t && (v.pos - q).length() < 12.)
            {
                a.novo(t, q, (h >> 20) as u8);
            }
        } else if p.y + 6 < y {
            for dy in 1..=7 {
                let at = IVec3::new(x, p.y + dy, z);
                if self.world.is_solid(at + IVec3::new(0, 1, 0))
                    && self.world.get_block(at) == crate::block::AIR
                {
                    let (s, l) = self.world.get_light(at);
                    if habitat(Morcego, b, true, s.max(l)) {
                        a.novo(
                            Morcego,
                            Vec3::new(x as f32 + 0.5, at.y as f32, z as f32 + 0.5),
                            h as u8,
                        );
                    }
                    break;
                }
            }
        }
    }
    pub(super) fn tick_fauna(&mut self, dt: f32, alvo: bool) {
        self.world.fauna.pulso += dt;
        if self.world.fauna.pulso < 0.1 {
            return;
        }
        let mut a = std::mem::take(&mut self.world.fauna);
        let tempo = a.pulso.min(0.25);
        a.pulso = 0.;
        a.ciclo = a.ciclo.wrapping_add(1);
        if a.ciclo % 61 == 0 && self.world.dimension == Dimension::Overworld {
            self.entrada_fauna(&mut a);
            if let Some(b) = a
                .bichos
                .iter()
                .find(|x| x.tipo == Papagaio && (x.pos - self.player.pos).length() < 15.)
            {
                if let Some(m) = self
                    .mobs
                    .iter()
                    .take(48)
                    .find(|m| m.health > 0. && (m.pos - b.pos).length() < 12.)
                {
                    self.audio.play_at(
                        Self::mob_voice(m.kind),
                        self.player.eye(),
                        self.right_vec(),
                        b.pos,
                    );
                }
            }
        }
        #[cfg(feature = "experimental-jukebox")]
        if a.ciclo % 5 == 0 && a.bichos.iter().any(|b| b.tipo == Papagaio) {
            a.musica = self
                .world
                .jukeboxes
                .occupied
                .iter()
                .take(64)
                .find(|(p, r)| {
                    r.playing
                        && (Vec3::new(p.pos.x as f32, p.pos.y as f32, p.pos.z as f32)
                            - self.player.pos)
                            .length()
                            < 24.
                })
                .map(|(p, _)| Vec3::new(p.pos.x as f32, p.pos.y as f32, p.pos.z as f32));
        }
        if self.player.vel.y > 3. {
            for b in &mut a.bichos {
                b.ombro = false
            }
        }
        a.passo(&self.world, self.player.pos, tempo, a.musica);
        if a.ciclo % 10 == 0
            && alvo
            && a.bichos
                .iter()
                .any(|b| b.tipo == Endermite && (b.pos - self.player.pos).length() < 1.1)
        {
            self.survival.damage_reduced(1., &self.items);
        }
        // Cavalos sem jogador não se deslocam. Solta o vínculo ao montar ou matar.
        if a.cavaleiro
            .is_some_and(|(_, h, _)| self.horses.ridden() == Some(h))
        {
            a.cavaleiro = None;
        }
        if alvo
            && a.ciclo % 5 == 0
            && self.mobs.len() < 64
            && self.settings.difficulty != crate::shell::Difficulty::Peaceful
            && a.montarias.iter().any(|m| m.armadilha)
        {
            if let Some((id, q)) = a.disparar(self.horses.records(), self.player.pos) {
                let pos = q + Vec3::new(0., 1.3, 0.);
                let m = Mob::new(
                    MobKind::Skeleton,
                    pos,
                    0x3571000000000000 | ((id as u64) << 1),
                );
                a.cavaleiro = Some((m.id, id, pos));
                self.mobs.push(m);
                self.particles
                    .spawn_burst(pos, crate::texture::TILE_WOOL, 10, 2., 1., 0.5);
            }
        }
        self.world.fauna = a;
    }
    pub(super) fn usar_carga(&mut self, id: u32, agachado: bool) -> bool {
        let item = self.held_stack().map(|s| s.item);
        if matches!(item, Some(ITEM_GOLDEN_APPLE | ITEM_GOLDEN_CARROT)) {
            let mut a = std::mem::take(&mut self.world.fauna);
            let usado = a.cruzar(
                &self.world,
                &mut self.horses,
                id,
                &mut self.survival.inventory,
            );
            self.world.fauna = a;
            return usado;
        }
        let Some(m) = self.world.fauna.montarias.iter_mut().find(|m| m.id == id) else {
            return false;
        };
        let domado = self.horses.records().iter().any(|h| h.id == id && h.tamed);
        (agachado || item == Some(ITEM_CHEST))
            && m.carga(&mut self.survival.inventory, &self.items, domado)
    }
    pub(super) fn soltar_carga(&mut self, id: u32, p: Vec3) {
        let a = &mut self.world.fauna;
        if a.cavaleiro.is_some_and(|(_, h, _)| h == id) {
            a.cavaleiro = None;
        }
        if let Some(k) = a.montarias.iter().position(|m| m.id == id) {
            let mut m = a.montarias.remove(k);
            if m.bau {
                m.carga.push(ItemStack::new(&self.items, ITEM_CHEST, 1))
            }
            for s in m.carga {
                self.drops
                    .push(DroppedItem::new(s, p, Vec3::new(0., 2., 0.)));
            }
        }
    }
    fn mirar_fauna(&self, o: Vec3, d: Vec3) -> Option<usize> {
        let a = &self.world.fauna;
        if a.bichos.is_empty() && a.gatos.is_empty() {
            return None;
        }
        let pets = a
            .gatos
            .iter()
            .enumerate()
            .map(|(k, g)| ((k + LIMITE) as u32, g.gato.pos(), g.gato.bounds()));
        let pequenos = a
            .bichos
            .iter()
            .enumerate()
            .filter(|(_, b)| !b.ombro && b.vida > 0.)
            .map(|(k, b)| (k as u32, b.pos, b.caixa()));
        let alcance = nearest_mob_hit(&self.mobs, o, d, 4.).map_or(4., |(_, t)| t);
        crate::vehicle::target(&self.world, o, d, alcance, pets.chain(pequenos)).map(|k| k as usize)
    }
    pub(super) fn usar_fauna(&mut self, o: Vec3, d: Vec3, click: bool) -> bool {
        let Some(k) = self.mirar_fauna(o, d) else {
            return false;
        };
        if !click {
            return true;
        }
        let mut a = std::mem::take(&mut self.world.fauna);
        let sorte = (self.farm_rng.next() % 3) as u8;
        let u = PlayerUse {
            player: DONO,
            mode: self.survival.mode,
            eye: o,
            direction: d,
            reach: 4.,
        };
        if k >= LIMITE {
            a.usar_gato(
                k - LIMITE,
                &self.world,
                &mut self.survival.inventory,
                u,
                sorte,
            );
        } else {
            a.usar(k, &mut self.survival.inventory, sorte);
        }
        self.world.fauna = a;
        true
    }
    pub(super) fn golpe_fauna(&mut self, o: Vec3, d: Vec3) -> bool {
        let Some(k) = self.mirar_fauna(o, d) else {
            return false;
        };
        if self.attack_cooldown > 0. {
            return true;
        }
        self.attack_cooldown = 0.45;
        let dano =
            attack_damage(self.held_stack(), &self.items) + self.survival.effects.attack_bonus();
        if k >= LIMITE {
            self.world.fauna.gatos[k - LIMITE]
                .gato
                .hurt(dano.ceil() as u8)
        } else {
            self.world.fauna.bichos[k].vida -= dano;
        }
        crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
        true
    }
}
impl App {
    pub(super) fn desenhar_montaria(
        &self,
        out: &mut Vec<GpuVertex>,
        id: u32,
        mut pose: HorseDrawPose,
    ) {
        let luz = self.light_at(pose.pos + Vec3::new(0., 1.1, 0.));
        let m = self.world.fauna.montarias.iter().find(|m| m.id == id);
        if let Some(m) = m {
            pose.coat = match m.raca {
                Raca::Burro => 5,
                Raca::Mula => 3,
                Raca::Zumbi => 4,
                Raca::Esqueleto => 0,
            };
        }
        let inicio = out.len();
        draw_horse(out, pose, luz);
        let Some(m) = m else { return };
        if m.raca == Raca::Zumbi {
            for v in &mut out[inicio..] {
                v.color = [0.24, 0.53, 0.27, 1.]
            }
        }
        if matches!(m.raca, Raca::Burro | Raca::Mula) {
            for s in [-1., 1.] {
                let t = crate::texture::TILE_WOOL;
                push_box(
                    out,
                    pose.pos,
                    Vec3::new(s * 0.12 - 0.05, 1.7, -0.57),
                    Vec3::new(s * 0.12 + 0.05, 2.04, -0.47),
                    pose.yaw,
                    t,
                    t,
                    [0.38, 0.31, 0.26],
                    luz,
                );
                if m.bau {
                    let c = crate::texture::TILE_CHEST_SIDE;
                    push_box(
                        out,
                        pose.pos,
                        Vec3::new(s * 0.42 - 0.13, 0.7, 0.1),
                        Vec3::new(s * 0.42 + 0.13, 1.2, 0.58),
                        pose.yaw,
                        c,
                        c,
                        [1.; 3],
                        luz,
                    );
                }
            }
        }
        if m.raca == Raca::Esqueleto {
            for z in [-0.31, -0.13, 0.05, 0.23] {
                push_box(
                    out,
                    pose.pos,
                    Vec3::new(-0.36, 0.7, z),
                    Vec3::new(0.36, 1.21, z + 0.07),
                    pose.yaw,
                    crate::texture::TILE_WOOL,
                    crate::texture::TILE_WOOL,
                    [0.55, 0.54, 0.5],
                    luz,
                );
            }
        }
    }
    pub(super) fn desenhar_fauna(&self, out: &mut Vec<GpuVertex>, time: f32) {
        let a = &self.world.fauna;
        let ativo =
            |p: Vec3| (p - self.player.pos).length() < 48. && self.world.is_resident(p.block_pos());
        let pelo = crate::texture::TILE_WOOL;
        for g in &a.gatos {
            let p = g.gato.pos();
            if !ativo(p) {
                continue;
            }
            let mesh = crate::cat_qa::visual::mesh(&g.gato, 0., true);
            felino(out, mesh, self.light_at(p), [0.87, 0.54, 0.28]);
            if let Some(pet) = g.gato.pet() {
                let y = if pet.ordered_sit { 0.36 } else { 0.43 };
                push_box(
                    out,
                    p,
                    Vec3::new(-0.145, y, -0.23),
                    Vec3::new(0.145, y + 0.058, -0.12),
                    0.,
                    pelo,
                    pelo,
                    g.coleira.rgb(),
                    self.light_at(p),
                );
            }
        }
        for b in &a.bichos {
            let mut p = b.pos;
            if !ativo(p) || b.vida <= 0. {
                continue;
            }
            if b.ombro {
                let r = self.right_vec();
                p = self.player.pos + r * 0.43 + Vec3::new(0., 1.38, 0.);
            }
            let luz = self.light_at(p);
            if b.tipo == Jaguatirica {
                felino(
                    out,
                    crate::cat_qa::visual::mesh_pose(false, p, 0.),
                    luz,
                    [0.94, 0.73, 0.27],
                );
                continue;
            }
            if b.danca {
                p.y += (time * 9.).sin().abs() * 0.18;
            }
            let mut cubo = |x, y, z, w: f32, h: f32, d: f32, c| {
                push_box(
                    out,
                    p,
                    Vec3::new(x - w / 2., y, z - d / 2.),
                    Vec3::new(x + w / 2., y + h, z + d / 2.),
                    if b.danca { (time * 6.).sin() } else { 0. },
                    pelo,
                    pelo,
                    c,
                    luz,
                )
            };
            let escuro = [0.09, 0.06, 0.1];
            let asa = (time * 19. + b.cor as f32).sin();
            match b.tipo {
                Morcego => {
                    let marrom = [0.27, 0.17, 0.14];
                    let y = if b.dorme { 0.31 } else { 0.49 };
                    cubo(
                        0.,
                        if b.dorme { 0.55 } else { 0.16 },
                        0.,
                        0.22,
                        0.4,
                        0.2,
                        marrom,
                    );
                    cubo(0., y, -0.04, 0.32, 0.25, 0.26, marrom);
                    for s in [-1., 1.] {
                        cubo(
                            s * 0.12,
                            if b.dorme { y - 0.14 } else { y + 0.2 },
                            0.,
                            0.1,
                            0.18,
                            0.08,
                            escuro,
                        );
                        cubo(s * 0.07, y + 0.1, -0.18, 0.04, 0.04, 0.04, escuro);
                        if b.dorme {
                            cubo(s * 0.12, 0.5, 0., 0.09, 0.44, 0.25, escuro)
                        } else {
                            for i in 1..=4 {
                                let t = i as f32;
                                cubo(
                                    s * t * 0.13,
                                    0.4 + t * asa * 0.07,
                                    0.,
                                    0.15,
                                    0.08,
                                    0.36 - 0.05 * t,
                                    escuro,
                                )
                            }
                        }
                    }
                }
                Papagaio => {
                    let cor = [
                        [0.85, 0.1, 0.07],
                        [0.12, 0.4, 0.93],
                        [0.3, 0.82, 0.19],
                        [0.1, 0.75, 0.84],
                        [0.52, 0.53, 0.53],
                    ][b.cor as usize];
                    cubo(0., 0.09, 0., 0.26, 0.37, 0.25, cor);
                    cubo(0., 0.4, -0.07, 0.3, 0.28, 0.29, cor);
                    cubo(0., 0.47, -0.25, 0.13, 0.12, 0.13, [0.97, 0.69, 0.12]);
                    cubo(0., 0.03, 0.16, 0.16, 0.18, 0.29, [0.15, 0.22, 0.72]);
                    for s in [-1., 1.] {
                        cubo(s * 0.09, 0.55, -0.22, 0.05, 0.05, 0.03, escuro);
                        cubo(
                            s * 0.18,
                            0.19 + if b.ombro { 0. } else { asa * 0.08 },
                            0.03,
                            0.11,
                            0.24,
                            0.22,
                            [0.12, 0.57, 0.38],
                        );
                    }
                }
                Endermite => {
                    for i in 0..4 {
                        let t = i as f32;
                        cubo(
                            (time * 11. + t).sin() * 0.035,
                            0.04,
                            t * 0.15 - 0.25,
                            0.35 - t * 0.04,
                            0.27 - t * 0.04,
                            0.16,
                            [0.34, 0.14, 0.49],
                        );
                    }
                    for s in [-1., 1.] {
                        cubo(s * 0.09, 0.18, -0.34, 0.05, 0.04, 0.04, [1., 0.28, 0.48]);
                    }
                }
                _ => {}
            }
        }
    }
}
fn felino(
    out: &mut Vec<GpuVertex>,
    mesh: crate::cat_qa::visual::CatMesh,
    light: [f32; 2],
    tint: [f32; 3],
) {
    for i in mesh.indices {
        let v = mesh.vertices[i as usize];
        let p = v.position;
        let n = v.normal;
        let c = if i / 24 == 2 {
            [0.94, 0.8, 0.66]
        } else if i / 24 >= 9 {
            tint.map(|x| x * 0.6)
        } else {
            tint
        };
        out.push(GpuVertex {
            position: [p.x, p.y, p.z],
            normal: [n.x, n.y, n.z],
            color: [c[0], c[1], c[2], 1.],
            uv: v.uv,
            tile: crate::texture::TILE_WOOL as u32,
            light,
        });
    }
}

#[test]
fn fauna_app_bau_clique_e_reabertura() {
    let mut a = App::build(AudioEngine::silent_for_test);
    a.world = World::new(19);
    a.base_seed = 19;
    a.screen = ShellScreen::Playing;
    a.survival.mode = GameMode::Survival;
    for x in 2..14 {
        for z in 2..14 {
            a.world
                .set_block(IVec3::new(x, 149, z), crate::block::STONE);
        }
    }
    a.player = Player::new(Vec3::new(8.5, 150., 10.5));
    a.player.yaw = 0.;
    a.player.pitch = -0.18;
    let id = a
        .horses
        .adicionar(&a.world, Vec3::new(8.5, 150., 7.5), true)
        .unwrap();
    a.world.fauna.registrar(id, Raca::Burro);
    a.survival.inventory.slots[0] = Some(ItemStack::new(&a.items, ITEM_CHEST, 1));
    a.use_right(true);
    assert!(a.world.fauna.montarias[0].bau);
    assert!(a.held_stack().is_none());
    let mut out = vec![];
    a.horse_vertices(&mut out);
    assert!(!out.is_empty());
    let pasta = std::env::temp_dir().join(format!(
        "fauna-app-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let entrada =
        crate::shell::create_world_entry(&pasta, "Teste", 19, GameMode::Survival.name()).unwrap();
    let path = entrada.save_path.clone();
    a.current_world = Some(entrada);
    assert!(a.save_game(), "{}", a.error_message);
    let mut b = App::build(AudioEngine::silent_for_test);
    b.load_save_in_preview_scope(&path, None).unwrap();
    assert_eq!(b.world.fauna.montarias, a.world.fauna.montarias);
    std::fs::remove_dir_all(pasta).unwrap();
}
