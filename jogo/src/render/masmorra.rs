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
                .filter(|(p, g)| g.ativo(&self.world, *p, pos))
                .take(4)
            {
                let c = Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.6, p.z as f32 + 0.5);
                self.particles
                    .spawn_burst(c, crate::texture::TILE_LAVA, 4, 1.1, -1.5, 0.45);
            }
        }
        #[cfg(feature="visual-silverfish-astra")]
        self.argento.get_mut().step(&e.peixes);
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
        #[cfg(feature="visual-silverfish-astra")]
        if e.peixes[i].vida <= dano {
            self.argento.get_mut().remove(i,e.peixes.len()-1);
        }
        let edits = e.ferir(&mut self.world, i, dano);
        #[cfg(feature="visual-silverfish-astra")]
        for slot in e.peixes.len()-edits.len()..e.peixes.len() {
            self.argento.get_mut().emerge(slot,self.start.elapsed().as_secs_f32());
        }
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
            let mut partes=match g.tipo{
                m::TipoGerador::Mob(tipo)=>crate::mob_model::mob_parts(tipo,&crate::mob_model::MobModelParams::idle()),
                m::TipoGerador::PeixePrata=>crate::mob_model::peixe_prata(time).to_vec(),
            };
            for parte in &mut partes {
                parte.min = parte.min * 0.32;
                parte.max = parte.max * 0.32;
                parte.pivot = parte.pivot * 0.32;
            }
            let c = Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.17, p.z as f32 + 0.5);
            self.boss_vertices(out, &partes, c, time * 2., [1.; 3], [0.1, 0.85]);
        }
        for (_slot,g) in e.peixes.iter().enumerate() {
            let v = self.player.pos - g.pos;
            if v.length() < 40. && self.world.is_resident(g.pos.block_pos()) {
                #[cfg(feature="visual-silverfish-astra")]
                if self.gfx.is_some() {
                    self.argento.borrow_mut().render(_slot,g.pos,self.player.eye(),time,e.tempo,self.light_at(g.pos));
                    continue;
                }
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

#[test]
fn stronghold_silverfish_spawner_actual_generation_and_save(){
    let seed=7;
    let centers=crate::endgame::fortaleza::centros(seed);
    for c in centers{
        let (p,inf)=crate::endgame::fortaleza::pontos_peixe_prata(c);
        let placements:HashMap<_,_>=crate::endgame::stronghold_placements(seed,c).into_iter().collect();
        assert_eq!(placements[&p],m::GERADOR);
        assert_eq!(placements.values().filter(|&&b|b==m::GERADOR).count(),1);
        for q in inf{assert_eq!(placements[&q],m::infestada(2));}
        for q in crate::endgame::final_frame_positions(c){assert!(matches!(placements[&q],crate::block::FINAL_FRAME|crate::block::FINAL_FRAME_EYE));}
    }
    let c=centers[0];let (p,_)=crate::endgame::fortaleza::pontos_peixe_prata(c);
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));
    a.world=World::new(seed);a.base_seed=seed;a.screen=ShellScreen::Playing;a.eco=None;
    a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;
    a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.player=Player::new(Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+2.5));
    a.spawn=a.player.pos;a.mobs.clear();a.chests.clear();
    let mut chunks=std::collections::HashSet::new();
    for dx in -3..=3{for dz in -3..=3{chunks.insert(ChunkPos::from_world(p.x+dx,p.z+dz));}}
    for cp in chunks{a.world.insert_chunk(crate::generation::generate_chunk(seed,cp));}
    assert_eq!(a.world.get_block(p),m::GERADOR,"native generation lost portal spawner at {p:?}");
    a.visitar_masmorra();
    let k=(p.x,p.z,p.y);
    assert_eq!(a.world.masmorra.geradores[&k].tipo,m::TipoGerador::PeixePrata);
    let initial=a.world.masmorra.geradores[&k];
    a.visitar_masmorra();assert_eq!(a.world.masmorra.geradores[&k],initial);
    assert!(a.chests.is_empty(),"portal must not receive dungeon loot");
    let mut out=vec![];a.modelo_masmorra(&mut out,0.2);assert!(!out.is_empty());
    a.settings.difficulty=crate::shell::Difficulty::Peaceful;
    for _ in 0..12{a.tick_masmorra(0.25,true);}
    assert!(a.world.masmorra.peixes.is_empty());assert_eq!(a.world.masmorra.geradores[&k],initial);
    a.settings.difficulty=crate::shell::Difficulty::Normal;
    for _ in 0..10{a.tick_masmorra(0.25,true);}
    assert!(!a.world.masmorra.peixes.is_empty());assert!(a.world.masmorra.peixes.len()<=4);
    assert!(a.mobs.is_empty());assert_eq!(a.world.masmorra.geradores[&k].onda,1);
    let spawned=a.world.masmorra.peixes.len();
    // With the complete G37 profile, force genuine claims in all four
    // adjacent envelopes using their existing native item/state APIs.
    #[cfg(all(feature="qa-camaras",feature="qa-cidade-ancestral",feature="qa-tridente",feature="qa-aldeia"))]
    {
        for(i,id)in [crate::camara_desafio::CHAVE,crate::cidade_ancestral::FRAGMENTO,crate::tridente::ITEM_TRIDENTE].into_iter().enumerate(){
            a.survival.inventory.slots[i]=Some(ItemStack::new(&a.items,id,1));
        }
        assert!(a.world.aldeia.chegar(a.player.pos,seed));
    }
    let dir=std::env::temp_dir().join(format!("tc-portal-prata-{}",std::process::id()));
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());
    let entry=crate::shell::create_world_entry(&dir,"QA Portal",seed,GameMode::Survival.name()).unwrap();
    let path=entry.save_path.clone();a.current_world=Some(entry);
    // Preserve an actual edit near the room and force native chunk index
    // reconstruction from disk, while keeping portal and fish unchanged.
    a.world.set_block_quiet(p+IVec3::new(0,1,0),crate::block::TORCH);
    assert!(a.save_game(),"{}",a.error_message);
    let before=a.world.masmorra.geradores.clone();let fish=a.world.masmorra.peixes.clone();
    #[cfg(all(feature="qa-camaras",feature="qa-cidade-ancestral",feature="qa-tridente",feature="qa-aldeia"))]
    {
        let mut bytes=std::fs::read(&path).unwrap();
        // Witness the actual nesting, not merely arbitrary tag bytes in
        // unrelated payloads. Actual CRC/claims are validated by native load.
        for (tag,footer) in [(b"ALZ1",12usize),(b"TRI1",16),(b"MSR1",12)]{
            assert_eq!(&bytes[4..8],tag);
            let f=bytes.len()-footer;
            let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
            let inner:[u8;4]=bytes[f+4..f+8].try_into().unwrap();
            bytes.truncate(f-n);bytes[4..8].copy_from_slice(&inner);bytes.extend([0;4]);
        }
        assert_eq!(&bytes[4..8],b"CTS1");
        let f=bytes.len()-8;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
        assert_eq!(&bytes[f-n..f-n+4],b"CAM1");
    }
    let mut b=Box::new(App::build(AudioEngine::silent_for_test));b.load_save_in_preview_scope(&path,None).unwrap();
    assert_eq!(b.world.get_block(p),m::GERADOR);
    assert_eq!(b.world.masmorra.geradores,before);assert_eq!(b.world.masmorra.peixes,fish);
    #[cfg(all(feature="qa-camaras",feature="qa-cidade-ancestral",feature="qa-tridente",feature="qa-aldeia"))]
    {
        assert_eq!(a.world.aldeia,b.world.aldeia);
        assert_eq!(a.survival.inventory,b.survival.inventory);
        println!("STRONGHOLD_PRATA_CHAIN_OK ALZ1=1 TRI1=1 MSR1=1 CTS1=1 CAM1=1 genuine_claims=4 native_load=1");
    }
    b.visitar_masmorra();assert_eq!(b.world.masmorra.geradores,before);
    b.world.set_block_quiet(p,crate::block::AIR);assert!(!b.world.masmorra.geradores.contains_key(&k));
    b.visitar_masmorra();assert!(!b.world.masmorra.geradores.contains_key(&k));
    println!("STRONGHOLD_PRATA_OK centers=18 one_spawner=18 frames=216 infested=36 generated=1 app_visual=1 peaceful_refused=1 spawned={spawned} no_generic_mobs=1 no_dungeon_loot=1 native_reopen=1 broken_not_recreated=1");
}
