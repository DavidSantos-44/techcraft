use super::*;
use crate::{
    aldeia_zumbi::*,
    item::*,
    math::Aabb,
    mob_model::{mob_parts, MobModelParams},
};
#[derive(Copy, Clone)]
enum Alvo {
    Visita,
    Lhama(usize),
    Doente(usize),
}
// Retain the existing immediate spit approximation until authoritative
// Java velocity/gravity/target data are available. Only resolve actual
// contact along that existing path using the native shape/body sweeps;
// a solid collision before the player's body must not deal direct damage.
fn spit_contact(w:&World,from:Vec3,to:Vec3,body:Aabb)->(Vec3,bool){
    let delta=to-from;let distance=delta.length();
    if !distance.is_finite()||distance<=1e-6{return (from,false);}
    let dir=delta*(1./distance);
    let block=crate::raycast::raycast_collision(w,from,dir,distance);
    let end=block.map_or(distance,|h|h.distance);
    let player=crate::endgame::ray_hit_aabb(body,from,dir,distance)
        .filter(|&d|block.is_none()||d<end);
    match player{
        Some(d)=>(from+dir*d,true),
        None=>(from+dir*end,false),
    }
}
impl App {
    #[cfg(feature="qa-resident-cure-clock")]
    pub(super) fn tick_resident_cures(&mut self){
        if self.world.dimension!=Dimension::Overworld||self.screen!=ShellScreen::Playing{return;}
        let listener=self.player.eye();let right=self.right_vec();
        for m in &mut self.mobs{
            let at=m.pos.block_pos();
            if self.streamer.is_active(ChunkPos::from_world(at.x,at.z))&&self.world.is_resident(at){
                if crate::resident_cure::tick(m,&self.world){
                    self.audio.play_at(Sound::ZombieVillagerConverted,listener,right,m.pos);
                }
            }
        }
    }
    pub(super) fn tick_aldeia(&mut self, dt: f32) {
        if self.world.dimension != Dimension::Overworld {
            #[cfg(feature="qa-trader-native-menu")] self.reconcile_trader_menu();
            return;
        }
        let mut a = std::mem::take(&mut self.world.aldeia);
        let dias = if self.day.paused {
            0.
        } else {
            dt / self.day.day_length_secs.max(1.)
        };
        if let Some(b) = a.ciclo(&self.world, self.player.pos, dias, !self.day.is_day()) {
            let v = a.visita.as_ref().unwrap();
            let tile = if b == Bebida::Leite {
                crate::texture::TILE_WOOL
            } else {
                crate::texture::TILE_WATER_BOTTLE
            };
            self.particles
                .spawn_burst(v.pos + Vec3::new(0., 1.5, 0.), tile, 8, 1., 1., 0.65);
        }
        #[cfg(feature="qa-llama-player-lead")]
        if a.has_paid_leads(){
            let anchor=self.player.pos+Vec3::new(0.,0.9,0.);
            for l in &mut a.lhamas{
                if l.step_paid_lead(&self.world,anchor,dt){
                    if let Some(stack)=l.release_paid_lead(&self.items){
                        self.drops.push(DroppedItem::new(stack,l.pos+Vec3::new(0.,0.6,0.),Vec3::new(0.,2.,0.)));
                    }
                }
            }
        }
        a.caravana(&self.world, self.player.pos, dt);
        self.world.aldeia = a;
        #[cfg(feature="qa-trader-native-menu")] self.reconcile_trader_menu();
    }
    fn alvo_aldeia(&self, o: Vec3, d: Vec3, interacao: bool) -> Option<Alvo> {
        let a = &self.world.aldeia;
        let mut t = 3.8;
        let mut alvo = None;
        let mut testar = |pos: Vec3, r: f32, x: Alvo| {
            let bb = Aabb {
                min: pos - Vec3::new(r, 0., r),
                max: pos + Vec3::new(r, 1.85, r),
            };
            if let Some(s) = crate::endgame::ray_hit_aabb(bb, o, d, t) {
                t = s;
                alvo = Some(x)
            }
        };
        if let Some(v) = a.visita.as_ref().filter(|v| !v.invisivel) {
            testar(v.pos, 0.35, Alvo::Visita)
        }
        for (i, l) in a.lhamas.iter().enumerate() {
            testar(l.pos, 0.48, Alvo::Lhama(i))
        }
        if !interacao {
            return alvo.filter(|_| raycast(&self.world, o, d, t).is_none());
        }
        if alvo.is_none() && self.held_stack().map(|s| s.item) != Some(ITEM_GOLDEN_APPLE) {
            return None;
        }
        if let Some((i, s)) = nearest_mob_hit(&self.mobs, o, d, t) {
            let m = &self.mobs[i];
            if !infectado(m) {
                return None;
            }
            alvo = Some(Alvo::Doente(i));
            t = s;
        }
        if raycast(&self.world, o, d, t).is_some() {
            None
        } else {
            alvo
        }
    }
    pub(super) fn usar_aldeia(&mut self, o: Vec3, d: Vec3, click: bool) -> bool {
        let Some(alvo) = self.alvo_aldeia(o, d, true) else {
            return false;
        };
        if !click {
            return true;
        }
        #[cfg(feature="qa-trader-native-menu")]
        if matches!(alvo,Alvo::Visita)&&self.try_open_trader_menu(){return true;}
        let creative=self.survival.mode.is_creative();
        #[cfg(feature="qa-llama-player-lead")]
        if let Alvo::Lhama(k)=alvo{
            if self.llama_lead_scope()&&self.use_paid_llama_lead(k){return true;}
            if self.llama_lead_requested()&&self.held_stack().is_some_and(|s|matches!(s.item,ITEM_LEAD|ITEM_STRING)){return true;}
        }
        let listener=self.player.eye();let right=self.right_vec();
        let a = &mut self.world.aldeia;
        let i = &mut self.survival.inventory;
        match alvo {
            Alvo::Doente(k) => {
                #[cfg(feature="qa-resident-cure-clock")]
                {
                    let rng=&mut self.farm_rng;
                    let started=crate::resident_cure::begin(&mut self.mobs[k],i,creative,self.settings.difficulty!=crate::shell::Difficulty::Peaceful,||rng.next());
                    if started{self.audio.play_at(Sound::ZombieVillagerCure,listener,right,self.mobs[k].pos);}
                    return started;
                }
                #[cfg(not(feature="qa-resident-cure-clock"))]
                return curar(&mut self.mobs[k], i);
            }
            Alvo::Visita => {
                let v=a.visita.as_mut().unwrap();
                if v.usar(i,&self.items){
                    self.audio.play_at(Sound::WanderingTraderYes,listener,right,v.pos);
                }
            }
            Alvo::Lhama(k) => {
                let l = &mut a.lhamas[k];
                if l.domada && i.held().map(|s| s.item) == Some(ITEM_STRING) {
                    a.lider = if a.lider == Some(k) { None } else { Some(k) }
                } else {
                    l.usar_com_modo(i,&self.items,creative)
                }
            }
        }
        true
    }
    /// Narrow signed proof: a tamed llama after the existing trader visit
    /// expires. The undifferentiated legacy pack cannot prove ownership
    /// of the trader's tether, so it is intentionally not transferable.
    #[cfg(feature="qa-llama-player-lead")]
    fn use_paid_llama_lead(&mut self,k:usize)->bool{
        let held=self.survival.inventory.held().map(|s|s.item);
        let a=&mut self.world.aldeia;
        let l=&mut a.lhamas[k];
        if l.paid_player_lead{
            if held.is_none()||held==Some(ITEM_LEAD){
                if let Some(stack)=l.release_paid_lead(&self.items){
                    self.drops.push(DroppedItem::new(stack,l.pos+Vec3::new(0.,0.6,0.),Vec3::new(0.,2.,0.)));
                }
            }
            return true; // no cargo/legacy string route while paid
        }
        if held==Some(ITEM_STRING){return true;} // not a lead in signed room
        if held!=Some(ITEM_LEAD){return false;}
        if self.survival.mode!=GameMode::Survival||a.visita.is_some()||a.lider.is_some(){return true;}
        l.attach_paid_lead(&mut self.survival.inventory,&self.items);
        true // an invalid or unsupported lead is not put into cargo
    }
    #[cfg(feature="qa-llama-player-lead")]
    pub(super)fn release_all_paid_llama_leads(&mut self){
        for l in &mut self.world.aldeia.lhamas{
            if let Some(stack)=l.release_paid_lead(&self.items){
                self.drops.push(DroppedItem::new(stack,l.pos+Vec3::new(0.,0.6,0.),Vec3::new(0.,2.,0.)));
            }
        }
    }
    pub(super) fn golpe_aldeia(&mut self, o: Vec3, d: Vec3) -> bool {
        let Some(Alvo::Lhama(k)) = self.alvo_aldeia(o, d, true) else {
            return false;
        };
        if self.attack_cooldown > 0. {
            return true;
        }
        self.attack_cooldown = 0.4;
        let dano =
            attack_damage(self.held_stack(), &self.items) + self.survival.effects.attack_bonus();
        crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
        let listener=self.player.eye();let right=self.right_vec();
        let a = &mut self.world.aldeia;
        let l = &mut a.lhamas[k];
        l.vida -= dano;
        if l.vida > 0. {
            // Java Snapshot 21w20a: llamas do not spit at players on
            // Peaceful. Damage inflicted on the llama is still real.
            if self.settings.difficulty != crate::shell::Difficulty::Peaceful {
                let boca = l.pos + Vec3::new(0., 1.5, 0.);
                // The attempt emits once, even if the existing contact
                // sweep then hits a wall. No flight/AI timing claim.
                self.audio.play_at(Sound::LlamaSpit,listener,right,boca);
                let (contact,hit)=spit_contact(&self.world,boca,o,self.player.aabb());
                for n in 0..7 {
                    self.particles.spawn_burst(
                        boca + (contact - boca) * (n as f32 / 7.),
                        crate::texture::TILE_WOOL,
                        1,
                        0.2,
                        1.,
                        0.25,
                    );
                }
                if hit&&self.survival.mode == GameMode::Survival {
                    // Existing G38 damage amount and native player damage
                    // carrier, not a claim of exact Java spit damage type.
                    self.survival.damage_reduced(1., &self.items);
                }
            }
        } else {
            let mut l = a.lhamas.remove(k);
            a.lider = None;
            #[cfg(feature="qa-llama-player-lead")]
            if let Some(stack)=l.release_paid_lead(&self.items){l.carga.push(stack);}
            l.carga.push(ItemStack::new(&self.items, ITEM_LEATHER, 1));
            if l.bau {
                l.carga.push(ItemStack::new(&self.items, ITEM_CHEST, 1))
            }
            if let Some(c)=l.cor {
                match l.red_carpet_paid {
                    Some(true)=>l.carga.push(ItemStack::new(&self.items,ITEM_RED_CARPET,1)),
                    Some(false)=>{}, // Creative did not debit a carpet.
                    None=>l.carga.push(ItemStack::new(&self.items,c.wool(),1)), // unchanged legacy claim
                }
            }
            for s in l.carga {
                self.drops
                    .push(DroppedItem::new(s, l.pos, Vec3::new(0., 2., 0.)));
            }
        }
        true
    }
    pub(super) fn desenhar_aldeia(&self, out: &mut Vec<GpuVertex>) {
        let a = &self.world.aldeia;
        let perto =
            |p: Vec3| (p - self.player.pos).length() < 70. && self.world.is_resident(p.block_pos());
        if let Some(v) = a
            .visita
            .as_ref()
            .filter(|v| (!v.invisivel || v.gole > 0.) && perto(v.pos))
        {
            let delta = self.player.pos - v.pos;
            self.boss_vertices(
                out,
                &mob_parts(MobKind::Villager, &MobModelParams::idle()),
                v.pos,
                delta.x.atan2(delta.z),
                [0.55, 0.85, 1.],
                self.light_at(v.pos),
            );
        }
        if let Some(v) = a.visita.as_ref().filter(|v| v.gole > 0. && perto(v.pos)) {
            let t = if v.invisivel {
                crate::texture::TILE_WATER_BOTTLE
            } else {
                crate::texture::TILE_WOOL
            };
            let pos = v.pos
                + (self.player.pos - v.pos).normalized() * 0.38
                + Vec3::new(0., 1.2 + 0.3 * (v.gole * 2.6).sin(), 0.);
            push_box(
                out,
                pos,
                Vec3::new(-0.1, -0.14, -0.1),
                Vec3::new(0.1, 0.14, 0.1),
                0.,
                t,
                t,
                [1.; 3],
                self.light_at(pos),
            );
        }
        if let Some(l) = a
            .lider
            .and_then(|k| a.lhamas.get(k))
            .filter(|l| perto(l.pos))
        {
            let f = self.player.look_dir();
            let r = f.cross(Vec3::new(0., 1., 0.)).normalized();
            push_fishing_line(
                out,
                self.player.eye() + f * 0.6 + r * 0.35 - Vec3::new(0., 0.3, 0.),
                l.pos + Vec3::new(0., 1.25, 0.),
                r,
                self.light_at(l.pos),
            );
        }
        #[cfg(feature="qa-llama-player-lead")]
        for l in a.lhamas.iter().filter(|l|l.paid_player_lead&&perto(l.pos)){
            let f=self.player.look_dir();let r=f.cross(Vec3::new(0.,1.,0.)).normalized();
            push_fishing_line(out,self.player.eye()+f*0.6+r*0.35-Vec3::new(0.,0.3,0.),
                l.pos+Vec3::new(0.,1.25,0.),r,self.light_at(l.pos));
        }
        for l in a.lhamas.iter().filter(|l| perto(l.pos)) {
            self.boss_vertices(
                out,
                &crate::mob_model::lhama(l),
                l.pos,
                l.yaw,
                [1., 0.94, 0.85],
                self.light_at(l.pos),
            );
        }
    }
    pub(super) fn dica_aldeia(&self) -> Option<String> {
        let a = &self.world.aldeia;
        if a.visita.is_none() && a.lhamas.is_empty() {
            return None;
        }
        Some(
            match self.alvo_aldeia(self.player.eye(), self.player.look_dir(), false)? {
                Alvo::Doente(_) => "Use fraqueza e maca dourada".into(),
                Alvo::Visita => {
                    #[cfg(feature="qa-trader-native-menu")]
                    if self.trader_menu_requested(){return Some("Ambulante | Botao direito: negociar".into());}
                    let v = a.visita.as_ref()?;
                    let Some((k,o))=v.oferta_atual() else{return Some("Ambulante | Oferta indisponivel".into());};
                    let estado=v.estado_compra(&self.survival.inventory,&self.items);
                    format!("Ambulante  {}x {} por {} esmeraldas  |  Restam {}  |  {}",o.result_count,nome_exibido(self.items.get(o.result_item)?.name),o.cost_count,o.max_uses.saturating_sub(v.usos[k]),estado.dica())
                }
                Alvo::Lhama(k) => {
                    let l = &a.lhamas[k];
                    #[cfg(feature="qa-llama-player-lead")]
                    if self.llama_lead_requested()&&l.domada{
                        let status=if l.paid_player_lead{"Trela paga | Clique para soltar"}else if a.visita.is_some(){"Aguarde o fim da visita"}else{"Trela para guiar | Tapete vermelho para decorar"};
                        return Some(format!("Lhama | Forca {} | Bau {}/{} | {}",l.forca,l.carga.len(),l.capacidade(),status));
                    }
                    if !l.domada {
                        "Lhama  |  Ofereca trigo".into()
                    } else {
                        format!("Lhama  |  Forca {}  |  Bau {}/{}  |  Linha para guiar  |  Tapete vermelho para decorar",l.forca,l.carga.len(),l.capacidade())
                    }
                }
            },
        )
    }
}
#[test]
fn aldeia_app() {
    use crate::alchemy::{all_potions, EffectKind, PotionKind};
    let mut a = App::build(AudioEngine::silent_for_test);
    a.world = World::new(993);
    a.base_seed = 993;
    a.screen = ShellScreen::Playing;
    a.eco = None;
    a.world
        .insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0, 0)));
    let base = Vec3::new(8.5, 150., 8.5);
    a.player = Player::new(base + Vec3::new(0., 0., 2.5));
    a.survival = SurvivalState::new();
    a.survival.mode = GameMode::Survival;
    a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.world.aldeia.chegar(base, 993);
    a.survival.inventory.slots[0] = Some(ItemStack::new(&a.items, ITEM_EMERALD, 6));
    a.use_right(true);
    assert_eq!(a.world.aldeia.visita.as_ref().unwrap().usos[0], 1);
    let mut out = vec![];
    a.desenhar_aldeia(&mut out);
    assert!(!out.is_empty());
    a.player.pos.x += 2.;
    a.survival.inventory.slots[0] = Some(ItemStack::new(&a.items, ITEM_WHEAT, 1));
    a.use_right(true);
    assert!(a.world.aldeia.lhamas[1].domada);
    let before = a.survival.health;
    assert!(a.golpe_aldeia(a.player.eye(), a.player.look_dir()));
    assert!(a.survival.health < before);
    a.player.pos.x += 3.;
    let mut m = Mob::new(MobKind::Villager, base + Vec3::new(5., 0., 0.), 987);
    let h = m.pos.block_pos();
    m.villager = Some(crate::village::VillagerData::new(
        Some(crate::village::Profession::Farmer),
        h,
        h,
        h,
        h,
    ));
    infectar(&mut m);
    let alvo = m.pos;
    a.mobs.push(m);
    let pocao = all_potions()
        .into_iter()
        .find(|s| s.splash && s.kind == PotionKind::Effect(EffectKind::Weakness))
        .unwrap()
        .item_id();
    a.splash_impact(alvo, pocao);
    a.survival.inventory.slots[0] = Some(ItemStack::new(&a.items, ITEM_GOLDEN_APPLE, 1));
    a.use_right(true);
    #[cfg(not(feature="qa-resident-cure-clock"))]
    assert_eq!(a.mobs.last().unwrap().kind, MobKind::Villager);
    #[cfg(feature="qa-resident-cure-clock")]
    {let m=a.mobs.last().unwrap();assert_eq!(m.kind,MobKind::ZombieVillager);assert!(m.resident_cure.is_some());}
    let pasta = std::env::temp_dir().join(format!(
        "aldeia-app-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let entrada =
        crate::shell::create_world_entry(&pasta, "Teste", 993, GameMode::Survival.name()).unwrap();
    let path = entrada.save_path.clone();
    a.current_world = Some(entrada);
    assert!(a.save_game(), "{}", a.error_message);
    let mut b = App::build(AudioEngine::silent_for_test);
    b.load_save_in_preview_scope(&path, None).unwrap();
    assert_eq!(b.world.aldeia, a.world.aldeia);
    std::fs::remove_dir_all(pasta).unwrap();
}

#[test]
fn g38_aldeia_spit_contact_and_peaceful(){
    use crate::shell::Difficulty;
    struct Temp(std::path::PathBuf);
    impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(993);a.base_seed=993;a.inactive.clear();
    a.screen=ShellScreen::Playing;a.eco=None;a.grabbed=true;a.ui_open=false;
    a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    a.survival=SurvivalState::new();
    a.survival.mode=GameMode::Survival;a.settings.difficulty=Difficulty::Normal;
    a.spawn=Vec3::new(8.5,150.,11.5);a.world_spawn=a.spawn;
    a.player=Player::new(a.spawn);
    let llama=Vec3::new(8.5,150.,8.5);
    a.world.aldeia.lhamas.push(Lhama::nova(llama,1));
    let aim=|app:&mut App|{
        let d=llama+Vec3::new(0.,0.25,0.)-app.player.eye();
        app.player.yaw=(-d.x).atan2(-d.z);
        app.player.pitch=d.y.atan2((d.x*d.x+d.z*d.z).sqrt());
        app.attack_cooldown=0.;app.mouse_left=true;app.grabbed=true;app.ui_open=false;
    };
    aim(&mut a);
    let before=a.survival.health;let llama_hp=a.world.aldeia.lhamas[0].vida;
    a.particles.clear();a.break_tick(0.05);
    assert!(a.world.aldeia.lhamas[0].vida<llama_hp);
    assert_eq!(a.survival.health,before-1.);
    assert_eq!(a.particles.len(),7);
    assert_eq!(a.audio.drain_test_events().into_iter().filter(|s|*s==Sound::LlamaSpit).count(),1);
    a.break_tick(0.05); // still within melee cooldown
    assert!(!a.audio.drain_test_events().contains(&Sound::LlamaSpit));
    // Aim below an overhead block, while the existing mouth-to-eye spit
    // path crosses the occupied block. The player's attack still connects.
    let wall=IVec3::new(8,151,9);
    a.world.set_block_quiet(wall,STONE);
    aim(&mut a);
    let before=a.survival.health;let llama_hp=a.world.aldeia.lhamas[0].vida;
    a.particles.clear();a.break_tick(0.05);
    assert!(a.world.aldeia.lhamas[0].vida<llama_hp,"player strike must reach the llama under the wall");
    assert_eq!(a.survival.health,before,"native contact must stop at wall");
    assert_eq!(a.particles.len(),7);
    assert_eq!(a.audio.drain_test_events().into_iter().filter(|s|*s==Sound::LlamaSpit).count(),1);
    a.world.set_block_quiet(wall,crate::block::AIR);
    a.settings.difficulty=Difficulty::Peaceful;
    aim(&mut a);
    let before=a.survival.health;let llama_hp=a.world.aldeia.lhamas[0].vida;
    a.particles.clear();a.break_tick(0.05);
    assert!(a.world.aldeia.lhamas[0].vida<llama_hp);
    assert_eq!(a.survival.health,before);assert!(a.particles.is_empty());
    assert!(!a.audio.drain_test_events().contains(&Sound::LlamaSpit));
    a.mouse_left=false;
    let temp=Temp(std::env::temp_dir().join(format!("tc-g38-llama-{}",std::process::id())));
    let entry=crate::shell::create_world_entry(&temp.0,"Lhama QA",993,GameMode::Survival.name()).unwrap();
    a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
    let state=a.world.aldeia.clone();
    let mut b=App::build(AudioEngine::silent_for_test);b.current_world=Some(entry.clone());
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(b.world.aldeia,state);assert_eq!(b.survival.health,before);
    b.settings.difficulty=Difficulty::Peaceful;b.screen=ShellScreen::Playing;
    // Restore the disposable empty geometry after native streaming on
    // load; the persisted llama/health assertions above precede setup.
    b.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    b.player=Player::new(a.spawn);
    aim(&mut b);
    let llama_hp=b.world.aldeia.lhamas[0].vida;
    b.particles.clear();b.break_tick(0.05);
    assert!(b.world.aldeia.lhamas[0].vida<llama_hp);
    assert_eq!(b.survival.health,before);assert!(b.particles.is_empty());
    assert!(!b.audio.drain_test_events().contains(&Sound::LlamaSpit));
    println!("G42_LLAMA_AUDIO_APP_OK open_attempt=1 wall_attempt=1 cooldown_silent=1 peaceful_silent=2 native_reopen=1");
    println!("G38_ALDEIA_SPIT_CONTACT_OK normal_hit=1 blocked=1 peaceful_no_spit=2 llama_hit=4 native_reopen=1 no_flight_claim=1");
}

#[test]
fn g38_llama_real_carpet_app_and_save(){
    use crate::dye_palette::DyeColor;
    struct Temp(std::path::PathBuf);
    impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(993);a.base_seed=993;a.inactive.clear();
    a.screen=ShellScreen::Playing;a.eco=None;a.grabbed=true;a.ui_open=false;
    a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    let base=Vec3::new(6.5,150.,8.5);
    a.spawn=base+Vec3::new(0.,0.,2.5);a.world_spawn=a.spawn;a.player=Player::new(a.spawn);
    a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;
    for x in [0.,2.,4.]{
        let mut l=Lhama::nova(base+Vec3::new(x,0.,0.),2);l.domada=true;
        a.world.aldeia.lhamas.push(l);
    }
    // An old save had only a wool color, not a real carpet claim.
    a.world.aldeia.lhamas[2].cor=Some(DyeColor::Blue);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_WOOL,1));
    a.use_right(true);
    assert!(a.world.aldeia.lhamas[0].cor.is_none());
    assert_eq!(a.survival.inventory.held().unwrap().item,ITEM_WOOL);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_RED_CARPET,2));
    a.use_right(true);
    assert_eq!(a.world.aldeia.lhamas[0].cor,Some(DyeColor::Red));
    assert_eq!(a.world.aldeia.lhamas[0].red_carpet_paid,Some(true));
    assert_eq!(a.survival.inventory.held().unwrap().count,1);
    a.use_right(true);assert_eq!(a.survival.inventory.held().unwrap().count,1);
    a.survival.mode=GameMode::Creative;
    a.survival.inventory.selected=1;
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,ITEM_RED_CARPET,1));
    a.player=Player::new(a.spawn+Vec3::new(2.,0.,0.));a.use_right(true);
    assert_eq!(a.world.aldeia.lhamas[1].red_carpet_paid,Some(false));
    assert_eq!(a.survival.inventory.held().unwrap().count,1);
    a.survival.inventory.slots[1]=None; // discard the Creative fixture item
    a.survival.mode=GameMode::Survival;
    let temp=Temp(std::env::temp_dir().join(format!("tc-carpet-g38-{}",std::process::id())));
    let entry=crate::shell::create_world_entry(&temp.0,"Tapete QA",993,GameMode::Survival.name()).unwrap();
    a.current_world=Some(entry.clone());
    assert!(a.save_game(),"{}",a.error_message);
    let saved=a.world.aldeia.clone();
    let data=std::fs::read(&entry.save_path).unwrap();assert!(data.windows(4).any(|b|b==b"CAR1"));
    let mut b=App::build(AudioEngine::silent_for_test);b.current_world=Some(entry.clone());
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(b.world.aldeia,saved);
    assert_eq!(b.survival.inventory.count_item(ITEM_RED_CARPET),1);
    b.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    b.survival.inventory.selected=2;b.screen=ShellScreen::Playing;
    b.grabbed=true;b.mouse_left=true;b.ui_open=false;
    for x in [0.,2.,4.]{
        // Each real App melee hit kills one low-health fixture llama.
        b.player=Player::new(a.spawn+Vec3::new(x,0.,0.));
        b.world.aldeia.lhamas[0].vida=0.5;b.attack_cooldown=0.;
        b.break_tick(0.05);
    }
    assert!(b.world.aldeia.lhamas.is_empty());
    assert!(!b.audio.drain_test_events().contains(&Sound::LlamaSpit)); // lethal hits do not retaliate
    let drop_count=|app:&App,id:crate::item::ItemId|app.drops.iter().filter(|d|d.stack.item==id).map(|d|u32::from(d.stack.count)).sum::<u32>();
    assert_eq!(drop_count(&b,ITEM_RED_CARPET),1); // paid carpet exactly once
    assert_eq!(drop_count(&b,DyeColor::Blue.wool()),1); // old wool claim unchanged
    assert_eq!(drop_count(&b,DyeColor::Red.wool()),0);
    assert_eq!(drop_count(&b,ITEM_LEATHER),3);
    assert_eq!(b.survival.inventory.count_item(ITEM_RED_CARPET),1);
    b.mouse_left=false;assert!(b.save_game(),"{}",b.error_message);
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert!(b.world.aldeia.lhamas.is_empty());
    assert_eq!(drop_count(&b,ITEM_RED_CARPET),1);
    assert_eq!(drop_count(&b,DyeColor::Blue.wool()),1);
    assert_eq!(drop_count(&b,DyeColor::Red.wool()),0);
    assert_eq!(b.survival.inventory.count_item(ITEM_RED_CARPET),1);
    println!("G38_LLAMA_CARPET_APP_OK wool_refused=1 paid=1 duplicate_refused=1 creative=1 carpet_drop=1 legacy_wool_drop=1 native_reopens=2 conserved=2");
}

#[test]
fn g39_infected_native_resident_app_reopens(){
    use crate::alchemy::EffectKind;
    struct Temp(std::path::PathBuf);
    impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(993);a.base_seed=993;a.inactive.clear();
    a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    a.screen=ShellScreen::Playing;a.eco=None;a.grabbed=true;a.ui_open=false;
    let pos=Vec3::new(8.5,150.,8.5);let home=pos.block_pos();
    a.spawn=pos+Vec3::new(0.,0.,2.5);a.world_spawn=a.spawn;a.player=Player::new(a.spawn);
    a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;
    let mut m=Mob::new(MobKind::Villager,pos,987);
    let id=m.id;
    let data=crate::village::VillagerData::new(Some(crate::village::Profession::Farmer),home,home,home,home);
    m.villager=Some(data);m.home_center=Some(home);infectar(&mut m);
    assert_eq!(m.kind,MobKind::ZombieVillager);
    assert_eq!(crate::vanilla_loot::mob_vanilla_id(m.kind),"zombie_villager");
    assert_eq!(crate::advancement::mob_entity_key(m.kind),"minecraft:zombie_villager");
    let mut out=vec![];a.mob_vertices(&mut out,&m);
    assert!(out.iter().any(|v|v.tile==crate::texture::TILE_ZOMBIE_VILLAGER_BODY as u32));
    assert!(out.iter().any(|v|v.tile==crate::texture::TILE_ZOMBIE_VILLAGER_FACE as u32));
    a.mobs.push(m);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_GOLDEN_APPLE,1));
    let temp=Temp(std::env::temp_dir().join(format!("tc-g39-infected-{}",std::process::id())));
    let entry=crate::shell::create_world_entry(&temp.0,"Residente QA",993,GameMode::Survival.name()).unwrap();
    a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
    let bytes=std::fs::read(&entry.save_path).unwrap();
    assert_eq!(crate::save::save_version_of(&bytes),Some(u32::from_le_bytes(*b"ALZ1")));
    let mut b=App::build(AudioEngine::silent_for_test);b.current_world=Some(entry.clone());
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    let idx=b.mobs.iter().position(|mob|mob.id==id).unwrap();
    assert_eq!(b.mobs[idx].kind,MobKind::ZombieVillager);
    assert_eq!(b.mobs[idx].villager.unwrap().profession,data.profession);
    assert_eq!(b.mobs[idx].home_center,Some(home));
    assert_eq!(b.mobs[idx].cure_timer,0.);
    assert_eq!(b.survival.inventory.count_item(ITEM_GOLDEN_APPLE),1);
    out.clear();b.mob_vertices(&mut out,&b.mobs[idx]);
    assert!(out.iter().any(|v|v.tile==crate::texture::TILE_ZOMBIE_VILLAGER_FACE as u32));
    b.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    b.screen=ShellScreen::Playing;b.grabbed=true;b.ui_open=false;
    b.player=Player::new(a.spawn);
    b.use_right(true);assert_eq!(b.mobs[idx].kind,MobKind::ZombieVillager);
    assert_eq!(b.survival.inventory.count_item(ITEM_GOLDEN_APPLE),1);
    b.mobs[idx].effects.apply(EffectKind::Weakness,0,30.);
    assert!(!b.mobs[idx].try_start_cure(ITEM_GOLDEN_APPLE)); // do not cross into native timer
    b.use_right(true);
    #[cfg(feature="qa-resident-cure-clock")]
    {
        assert_eq!(b.mobs[idx].kind,MobKind::ZombieVillager);
        let left=b.mobs[idx].resident_cure.unwrap().ticks();
        b.streamer.prime(&mut b.world,ChunkPos::new(0,0),0);
        for _ in 0..left{b.tick_resident_cures();}
    }
    assert_eq!(b.mobs[idx].kind,MobKind::Villager);
    assert_eq!(b.mobs[idx].id,id);
    assert_eq!(b.mobs[idx].villager.unwrap().profession,data.profession);
    assert_eq!(b.survival.inventory.count_item(ITEM_GOLDEN_APPLE),0);
    assert!(b.save_game(),"{}",b.error_message);
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    let resumed=b.mobs.iter().find(|mob|mob.id==id).unwrap();
    assert_eq!(resumed.kind,MobKind::Villager);
    assert_eq!(resumed.villager.unwrap().profession,data.profession);
    assert_eq!(b.survival.inventory.count_item(ITEM_GOLDEN_APPLE),0);
    println!("G39_NATIVE_INFECTED_APP_OK id_preserved=1 native_face_body=1 loot_key=1 advancement_key=1 native_reopens=2 weakness_refused=1 legacy_cure_retained={} no_native_timer=1",u8::from(!cfg!(feature="qa-resident-cure-clock")));
}

#[test]
fn g41_trader_atomic_feedback_app_native_save(){
    struct Temp(std::path::PathBuf);
    impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(993);a.base_seed=993;a.inactive.clear();
    a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    a.screen=ShellScreen::Playing;a.eco=None;a.grabbed=true;a.ui_open=false;
    let pos=Vec3::new(8.5,150.,8.5);
    a.spawn=pos+Vec3::new(0.,0.,2.5);a.world_spawn=a.spawn;a.player=Player::new(a.spawn);
    a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;
    assert!(a.world.aldeia.chegar(pos,993));
    let hint=|a:&App,expected:&str|{
        let before=a.survival.inventory.clone();
        let v=a.world.aldeia.visita.clone();
        assert!(a.dica_aldeia().unwrap().contains(expected),"esperado {expected}, recebeu {:?}",a.dica_aldeia());
        assert_eq!(a.survival.inventory,before);
        assert_eq!(a.world.aldeia.visita,v);
    };
    // Empty hand changes offer once on a real click, never a purchase.
    hint(&a,"Mao vazia: proxima oferta");
    a.use_right(false);assert_eq!(a.world.aldeia.visita.as_ref().unwrap().indice,0);
    for k in [1,2,3,0]{
        a.use_right(true);
        let v=a.world.aldeia.visita.as_ref().unwrap();
        assert_eq!(v.indice,k);assert_eq!(v.usos,[0;4]);
    }
    // A renamed emerald cannot accidentally authorize a debit of
    // otherwise plain backpack emeralds.
    let mut special=ItemStack::new(&a.items,ITEM_EMERALD,1);
    special.name=ItemName::new("Lembranca");
    a.survival.inventory.slots[0]=Some(special);
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,ITEM_EMERALD,64));
    let before=a.survival.inventory.clone();
    hint(&a,"Use esmeralda comum");a.use_right(true);
    assert_eq!(a.survival.inventory,before);
    assert_eq!(a.world.aldeia.visita.as_ref().unwrap().usos,[0;4]);
    // Missing cost and capacity rollback both money and stock.
    a.survival.inventory=Inventory::new();
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_EMERALD,2));
    let before=a.survival.inventory.clone();
    hint(&a,"Esmeraldas insuficientes");a.use_right(true);
    assert_eq!(a.survival.inventory,before);
    assert_eq!(a.world.aldeia.visita.as_ref().unwrap().usos,[0;4]);
    a.survival.inventory.slots.fill(Some(ItemStack::new(&a.items,ITEM_COBBLESTONE,64)));
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_EMERALD,64));
    let before=a.survival.inventory.clone();
    hint(&a,"Inventario cheio");a.use_right(true);
    assert_eq!(a.survival.inventory,before);
    assert_eq!(a.world.aldeia.visita.as_ref().unwrap().usos,[0;4]);
    assert!(!a.audio.drain_test_events().contains(&Sound::WanderingTraderYes));
    // Full inventory is valid if exact payment empties a slot.
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_EMERALD,3));
    hint(&a,"Botao direito: comprar");
    a.use_right(false);assert_eq!(a.survival.inventory.count_item(ITEM_EMERALD),3);
    a.use_right(true);
    assert_eq!(a.survival.inventory.slots[0],Some(ItemStack::new(&a.items,ITEM_SAPLING,1)));
    assert_eq!(a.survival.inventory.count_item(ITEM_EMERALD),0);
    assert_eq!(a.world.aldeia.visita.as_ref().unwrap().usos,[1,0,0,0]);
    assert_eq!(a.audio.drain_test_events().into_iter().filter(|s|*s==Sound::WanderingTraderYes).count(),1);
    // Prepare an additional inventory fixture, keeping the one result
    // and buying the four remaining units. This is not a refill.
    a.survival.inventory=Inventory::new();
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_EMERALD,15));
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,ITEM_SAPLING,1));
    for _ in 0..4{hint(&a,"Botao direito: comprar");a.use_right(true);}
    assert_eq!(a.survival.inventory.count_item(ITEM_EMERALD),3);
    assert_eq!(a.survival.inventory.count_item(ITEM_SAPLING),5);
    assert_eq!(a.audio.drain_test_events().into_iter().filter(|s|*s==Sound::WanderingTraderYes).count(),4);
    hint(&a,"Esgotado");
    let before=a.survival.inventory.clone();
    a.use_right(true);assert_eq!(a.survival.inventory,before);
    assert_eq!(a.world.aldeia.visita.as_ref().unwrap().usos,[5,0,0,0]);
    assert!(!a.audio.drain_test_events().contains(&Sound::WanderingTraderYes));
    // The existing day/night transition must not re-stock this visit.
    let mut state=std::mem::take(&mut a.world.aldeia);
    assert_eq!(state.ciclo(&a.world,a.spawn,0.01,true),Some(Bebida::Invisibilidade));
    assert_eq!(state.ciclo(&a.world,a.spawn,0.01,false),Some(Bebida::Leite));
    assert_eq!(state.visita.as_ref().unwrap().usos,[5,0,0,0]);a.world.aldeia=state;
    let temp=Temp(std::env::temp_dir().join(format!("tc-g41-trader-{}",std::process::id())));
    let entry=crate::shell::create_world_entry(&temp.0,"Ambulante QA",993,GameMode::Survival.name()).unwrap();
    a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
    let saved=a.world.aldeia.clone();
    let mut b=App::build(AudioEngine::silent_for_test);b.current_world=Some(entry.clone());
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(b.world.aldeia,saved);assert_eq!(b.survival.inventory,before);
    b.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    b.player=Player::new(a.spawn);b.screen=ShellScreen::Playing;b.grabbed=true;b.ui_open=false;
    hint(&b,"Esgotado");b.use_right(true);
    assert!(!b.audio.drain_test_events().contains(&Sound::WanderingTraderYes));
    assert_eq!(b.survival.inventory,before);
    assert_eq!(b.world.aldeia.visita.as_ref().unwrap().usos,[5,0,0,0]);
    assert!(b.save_game(),"{}",b.error_message);
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(b.world.aldeia,saved);assert_eq!(b.survival.inventory,before);
    println!("G42_TRADER_DIRECT_AUDIO_APP_OK paid=5 selection_refusals_silent=1 exhausted_silent=2 native_reopens=2");
    println!("G41_TRADER_APP_OK empty_cycle4=1 no_hold_repeat=1 named_refused=1 insufficient_refused=1 no_room_rollback=1 freed_slot_paid=1 total_paid=5 exhausted_refused=1 day_night_no_restock=1 native_reopens=2");
}


#[cfg(all(test,feature="qa-llama-player-lead"))]
#[test]
fn g42_paid_llama_lead_signed_app_reopen(){
    use crate::aldeia_zumbi::llama_lead_scope::*;
    struct Temp(std::path::PathBuf);
    impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let temp=Temp(std::env::temp_dir().join(format!("tc-g42-paid-llama-{}",std::process::id())));
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(SEED);a.base_seed=SEED;a.inactive.clear();
    let terrain=|w:&mut World|{
        w.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
        for x in 1..15{for z in 1..15{
            w.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);
            for y in 150..153{w.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
        }}
    };
    terrain(&mut a.world);
    let pos=Vec3::new(8.5,150.,8.5);
    a.screen=ShellScreen::Playing;a.eco=None;a.grabbed=true;a.ui_open=false;
    a.spawn=pos+Vec3::new(2.,0.,2.5);a.world_spawn=a.spawn;a.player=Player::new(a.spawn);
    a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;
    assert!(a.world.aldeia.chegar(pos,SEED));
    a.world.aldeia.lhamas[1].domada=true;
    a.world.aldeia.lhamas[1].red_carpet_paid=Some(true);
    a.world.aldeia.lhamas[1].cor=Some(crate::dye_palette::DyeColor::Red);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_LEAD,3));
    let entry=crate::shell::create_world_entry(&temp.0.join("mundos"),SLUG,SEED,GameMode::Survival.name()).unwrap();
    a.current_world=Some(entry.clone());a.trader_menu_test_root=Some(temp.0.clone());
    std::fs::write(temp.0.join(ROOT_MARKER),ROOT_MAGIC).unwrap();
    std::fs::write(entry.dir.join(ROOM_MARKER),ROOM_MAGIC).unwrap();
    // Existing signed files are mandatory; the real stage creates it
    // through the same native codec before the first App save.
    std::fs::write(&entry.save_path,crate::save::game_to_bytes(&a.world,None,&std::collections::HashMap::new())).unwrap();
    assert!(a.save_game(),"{}",a.error_message);
    std::fs::remove_file(entry.dir.join(ROOM_MARKER)).unwrap();
    let count=|b:&App|b.survival.inventory.count_item(ITEM_LEAD);
    let drops=|b:&App|b.drops.iter().filter(|d|d.stack.item==ITEM_LEAD).map(|d|u32::from(d.stack.count)).sum::<u32>();
    a.use_right(true);assert_eq!(count(&a),3);assert!(!a.world.aldeia.has_paid_leads());
    std::fs::write(temp.0.join(ROOT_MARKER),ROOT_MAGIC).unwrap();
    std::fs::write(entry.dir.join(ROOM_MARKER),ROOM_MAGIC).unwrap();
    a.use_right(true);assert_eq!(count(&a),3);assert!(!a.world.aldeia.has_paid_leads()); // trader ownership unavailable
    a.world.aldeia.visita.as_mut().unwrap().restante=0.0001;
    a.day.paused=false;let dt=a.day.day_length_secs.max(1.)*0.001;a.tick_aldeia(dt);
    assert!(a.world.aldeia.visita.is_none());assert_eq!(a.world.aldeia.lhamas.len(),1);
    a.day.paused=true;
    a.survival.mode=GameMode::Creative;
    a.use_right(true);assert_eq!(count(&a),3);assert!(!a.world.aldeia.has_paid_leads());
    a.survival.mode=GameMode::Survival;a.survival.inventory.selected=1;
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,ITEM_STRING,1));
    a.use_right(true);assert!(a.world.aldeia.lider.is_none());assert!(!a.world.aldeia.has_paid_leads());
    a.survival.inventory.selected=0;a.use_right(true);
    assert!(a.world.aldeia.lhamas[0].paid_player_lead);assert_eq!(count(&a),2);
    // A later visitor may expire; the paid tame resident survives
    // unchanged, without retaining either new untamed visitor llama.
    assert!(a.world.aldeia.chegar(pos,SEED));a.world.aldeia.visita.as_mut().unwrap().restante=0.0001;
    a.day.paused=false;a.tick_aldeia(dt);a.day.paused=true;
    assert_eq!(a.world.aldeia.lhamas.len(),1);assert!(a.world.aldeia.lhamas[0].paid_player_lead);assert_eq!(drops(&a),0);
    assert!(a.save_game(),"{}",a.error_message);
    let saved=std::fs::read(&entry.save_path).unwrap();assert!(saved.windows(4).any(|b|b==b"LPL1"));
    // Without signed capability the exact same save cannot be opened.
    let mut outside=App::build(AudioEngine::silent_for_test);
    assert!(outside.load_save_in_preview_scope(&entry.save_path,None).is_err());
    std::fs::remove_file(entry.dir.join(ROOM_MARKER)).unwrap();
    assert!(!a.save_game());assert_eq!(std::fs::read(&entry.save_path).unwrap(),saved);
    std::fs::write(entry.dir.join(ROOM_MARKER),ROOM_MAGIC).unwrap();
    let mut b=App::build(AudioEngine::silent_for_test);b.current_world=Some(entry.clone());
    b.trader_menu_test_root=Some(temp.0.clone());b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    terrain(&mut b.world);b.screen=ShellScreen::Playing;b.grabbed=true;b.ui_open=false;b.day.paused=true;
    assert!(b.world.aldeia.lhamas[0].paid_player_lead);assert_eq!(count(&b),2);
    assert_eq!(b.world.aldeia.lhamas[0].red_carpet_paid,Some(true));
    let llama=b.world.aldeia.lhamas[0].pos;
    b.player.pos=llama+Vec3::new(0.,-0.9,6.);
    b.tick_aldeia(0.05);assert_eq!(b.world.aldeia.lhamas[0].pos,llama);
    b.player.pos=llama+Vec3::new(0.,-0.9,8.);
    b.tick_aldeia(0.05);let moved=b.world.aldeia.lhamas[0].pos;
    assert!(moved.z>llama.z&&moved.z<llama.z+1.);
    // Exact representable boundary fixture, independent of sub-block rounding.
    b.world.aldeia.lhamas[0].pos=llama;
    b.player.pos=llama+Vec3::new(0.,-0.9,10.);
    b.tick_aldeia(0.05);assert!(b.world.aldeia.lhamas[0].paid_player_lead);
    b.player.pos=b.world.aldeia.lhamas[0].pos+Vec3::new(0.,-0.9,10.1);
    b.tick_aldeia(0.05);b.tick_aldeia(0.05);
    assert!(!b.world.aldeia.has_paid_leads());assert_eq!(drops(&b),1);
    // Reattach, detach exactly once with an empty hand, then reattach/kill.
    b.player=Player::new(b.world.aldeia.lhamas[0].pos+Vec3::new(0.,0.,2.5));
    b.use_right(true);assert!(b.world.aldeia.has_paid_leads());assert_eq!(count(&b),1);
    b.survival.inventory.selected=3;b.use_right(true);b.use_right(true);
    assert!(!b.world.aldeia.has_paid_leads());assert_eq!(drops(&b),2);
    b.survival.inventory.selected=0;b.use_right(true);assert!(b.world.aldeia.has_paid_leads());assert_eq!(count(&b),0);
    b.world.aldeia.lhamas[0].vida=0.5;b.attack_cooldown=0.;
    assert!(b.golpe_aldeia(b.player.eye(),b.player.look_dir()));
    assert!(b.world.aldeia.lhamas.is_empty());assert_eq!(drops(&b),3);
    assert!(b.save_game(),"{}",b.error_message);b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(drops(&b),3);assert_eq!(count(&b),0);
    assert!(!b.world.aldeia.has_paid_leads());
    // Separate disposable paid lead for the actual death callback.
    terrain(&mut b.world);b.screen=ShellScreen::Playing;b.grabbed=true;b.ui_open=false;
    let mut l=Lhama::nova(llama,2);l.domada=true;b.world.aldeia.lhamas.push(l);
    b.player=Player::new(llama+Vec3::new(0.,0.,2.5));
    b.survival.inventory.selected=0;b.survival.inventory.slots[0]=Some(ItemStack::new(&b.items,ITEM_LEAD,1));
    b.use_right(true);assert!(b.world.aldeia.has_paid_leads());assert_eq!(count(&b),0);
    b.survival.health=0.;b.on_player_death();assert!(!b.world.aldeia.has_paid_leads());
    assert_eq!(drops(&b),4);
    println!("G42_LLAMA_LEAD_APP_OK paid=3 missing_markers_refused=1 trader_refused=1 creative_refused=1 string_refused=1 expiry_retained=2 short6=1 pull8=1 exact10_held=1 snap10_1=1 detach=1 llama_death=1 player_death=1 drops=4 native_reopens=2 out_of_scope_refused=1");
}

#[test]
fn g42_llama_cargo_guard_app(){
    struct Temp(std::path::PathBuf);
    impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let temp=Temp(std::env::temp_dir().join(format!("tc-g42-llama-cargo-{}",std::process::id())));
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(993);a.base_seed=993;a.inactive.clear();
    a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    a.screen=ShellScreen::Playing;a.eco=None;a.grabbed=true;a.ui_open=false;
    let pos=Vec3::new(8.5,150.,8.5);
    a.spawn=pos+Vec3::new(0.,0.,2.5);a.world_spawn=a.spawn;a.player=Player::new(a.spawn);
    a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;
    let mut l=Lhama::nova(pos,2);l.domada=true;l.bau=true;a.world.aldeia.lhamas.push(l);
    let mut boots=ItemStack::new(&a.items,ITEM_IRON_BOOTS,1);
    boots.durability=Some(17);boots.name=crate::item::ItemName::new("Botas QA");
    boots.enchants.set(crate::enchant::Enchantment::Protection,2);
    assert!(crate::save::alz1_cargo_stack(boots,&a.items));
    a.survival.inventory.slots[0]=Some(boots);a.use_right(true);
    assert!(a.survival.inventory.slots[0].is_none());assert_eq!(a.world.aldeia.lhamas[0].carga,[boots]);
    let invalids=[ItemStack{count:0,..ItemStack::new(&a.items,ITEM_STONE,1)},
        ItemStack{count:65,..ItemStack::new(&a.items,ITEM_STONE,1)},ItemStack{durability:Some(0),..boots}];
    for bad in invalids{
        a.survival.inventory.slots[0]=Some(bad);a.use_right(true);
        assert_eq!(a.survival.inventory.slots[0],Some(bad));assert_eq!(a.world.aldeia.lhamas[0].carga,[boots]);
    }
    a.survival.inventory.slots[0]=None; // disposable malformed fixtures only
    let entry=crate::shell::create_world_entry(&temp.0,"QA carga lhama",993,GameMode::Survival.name()).unwrap();
    a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
    let before=std::fs::read(&entry.save_path).unwrap();
    // A malformed in-memory carrier, even if supplied by another subsystem,
    // cannot replace a previously valid save or reach the native writer.
    a.world.aldeia.lhamas[0].carga.push(invalids[1]);
    assert!(!a.save_game());assert_eq!(std::fs::read(&entry.save_path).unwrap(),before);
    a.world.aldeia.lhamas[0].carga.pop();
    #[cfg(feature="qa-feather-runtime-room")]
    {
        let typed=crate::item::ItemComponents::restore_feather(boots,[1,4,0,0],&a.items).unwrap();
        a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;
        a.survival.inventory.slots[0]=Some(typed);
        a.use_right(true);assert_eq!(a.survival.inventory.slots[0],Some(typed));
        assert_eq!(a.world.aldeia.lhamas[0].carga,[boots]);
        a.survival.inventory.slots[0]=None; // fixture injected solely to test refusal
        a.world.aldeia.lhamas[0].carga.push(typed);
        assert!(!a.save_game());assert_eq!(std::fs::read(&entry.save_path).unwrap(),before);
        a.world.aldeia.lhamas[0].carga.pop();
        println!("G42_LLAMA_CARGO_TYPED_OK preserved_inventory=1 writer_refused=1 disk_unchanged=1");
    }
    let mut b=App::build(AudioEngine::silent_for_test);b.current_world=Some(entry.clone());
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(b.world.aldeia.lhamas[0].carga,[boots]);
    b.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    b.player=Player::new(a.spawn);b.screen=ShellScreen::Playing;b.grabbed=true;b.ui_open=false;
    b.use_right(true);assert!(b.world.aldeia.lhamas[0].carga.is_empty());
    assert!(b.survival.inventory.slots.iter().any(|s|*s==Some(boots)));
    assert!(b.save_game(),"{}",b.error_message);
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert!(b.world.aldeia.lhamas[0].carga.is_empty());
    assert_eq!(b.survival.inventory.slots.iter().filter(|s|**s==Some(boots)).count(),1);
    println!("G42_LLAMA_CARGO_GUARD_OK malformed_clicks_refused=3 save_refused=1 exact_wear_name_enchant=1 native_reopens=2 recovered=1");
}

#[cfg(all(test,feature="qa-resident-cure-clock"))]
#[test]
fn resident_cure_actual_app_click_active_ticks_and_reopen(){
    use crate::alchemy::EffectKind;
    struct Temp(std::path::PathBuf);impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let temp=Temp(std::env::temp_dir().join(format!("tc-resident-cure-{}",std::process::id())));
    let entry=crate::shell::create_world_entry(&temp.0,"Ordinary resident",993,GameMode::Survival.name()).unwrap();
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(993);a.base_seed=993;a.inactive.clear();a.current_world=Some(entry.clone());
    a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for x in 5..=12{for z in 5..=13{a.world.set_block_quiet(IVec3::new(x,149,z),STONE);}}
    let pos=Vec3::new(8.5,150.,8.5);let home=pos.block_pos();
    a.spawn=pos+Vec3::new(0.,0.,2.5);a.world_spawn=a.spawn;a.player=Player::new(a.spawn);
    a.screen=ShellScreen::Playing;a.eco=None;a.grabbed=true;a.ui_open=false;
    a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;
    a.streamer.prime(&mut a.world,ChunkPos::new(0,0),0);
    let mut m=Mob::new(MobKind::Villager,pos,987);let data=crate::village::VillagerData::new(Some(crate::village::Profession::Farmer),home,home,home,home);
    let id=m.id;m.villager=Some(data);m.home_center=Some(home);infectar(&mut m);a.mobs.push(m);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_GOLDEN_APPLE,2));
    let idx=a.mobs.iter().position(|m|m.id==id).unwrap();
    a.use_right(true);assert!(a.mobs[idx].resident_cure.is_none());assert_eq!(a.survival.inventory.count_item(ITEM_GOLDEN_APPLE),2);
    assert!(!a.audio.drain_test_events().contains(&Sound::ZombieVillagerCure));
    a.mobs[idx].effects.apply(EffectKind::Weakness,0,30.);
    a.use_right(true);let initial=a.mobs[idx].resident_cure.unwrap().ticks();
    assert!((3600..=6000).contains(&initial));assert_eq!(a.mobs[idx].kind,MobKind::ZombieVillager);
    assert_eq!(a.survival.inventory.count_item(ITEM_GOLDEN_APPLE),1);
    assert_eq!(a.audio.drain_test_events().into_iter().filter(|s|*s==Sound::ZombieVillagerCure).count(),1);
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(ITEM_GOLDEN_APPLE),1);
    assert!(!a.audio.drain_test_events().contains(&Sound::ZombieVillagerCure));
    // Paused screen suppresses the clock; actual App update invokes the
    // shared 20 Hz clock once here and no private timer path.
    a.screen=ShellScreen::Paused;a.tick_resident_cures();assert_eq!(a.mobs[idx].resident_cure.unwrap().ticks(),initial);
    a.screen=ShellScreen::Playing;a.farm_acc=0.;a.update(0.05);
    let idx=a.mobs.iter().position(|m|m.id==id).unwrap();
    assert_eq!(a.mobs[idx].resident_cure.unwrap().ticks(),initial-1);
    for _ in 0..19{a.tick_resident_cures();}let left=initial-20;
    assert_eq!(a.mobs[idx].resident_cure.unwrap().ticks(),left);
    assert!(a.save_game(),"{}",a.error_message);
    let mut b=App::build(AudioEngine::silent_for_test);b.current_world=Some(entry.clone());
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();b.screen=ShellScreen::Playing;b.eco=None;
    let idx=b.mobs.iter().position(|m|m.id==id).unwrap();assert_eq!(b.mobs[idx].resident_cure.unwrap().ticks(),left);
    for _ in 0..left-1{b.tick_resident_cures();}
    assert_eq!(b.mobs[idx].kind,MobKind::ZombieVillager);assert_eq!(b.mobs[idx].resident_cure.unwrap().ticks(),1);
    assert!(!b.audio.drain_test_events().contains(&Sound::ZombieVillagerConverted));
    b.tick_resident_cures();assert_eq!(b.mobs[idx].kind,MobKind::Villager);assert_eq!(b.mobs[idx].id,id);
    assert_eq!(b.audio.drain_test_events().into_iter().filter(|s|*s==Sound::ZombieVillagerConverted).count(),1);
    b.tick_resident_cures();assert!(!b.audio.drain_test_events().contains(&Sound::ZombieVillagerConverted));
    assert_eq!(b.mobs[idx].villager.unwrap().profession,data.profession);
    assert_eq!(b.survival.inventory.count_item(ITEM_GOLDEN_APPLE),1);
    assert!(b.save_game(),"{}",b.error_message);b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    let m=b.mobs.iter().find(|m|m.id==id).unwrap();assert_eq!(m.kind,MobKind::Villager);assert!(m.resident_cure.is_none());
    println!("RESIDENT_CURE_APP_OK actual_click=1 weak_required=1 debit_once=1 pause=1 active_update=1 two_reopens=2 exact_delay={initial} identity=1");
}


#[cfg(all(test,feature="qa-generic-cure-native"))]
#[test]
fn generic_cure_native_actual_app_igloo_actor_reopen_and_identity(){
    use crate::alchemy::EffectKind;
    struct Temp(std::path::PathBuf);impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let temp=Temp(std::env::temp_dir().join(format!("tc-generic-cure-{}",std::process::id())));
    let entry=crate::shell::create_world_entry(&temp.0,"Ordinary igloo actor",138,GameMode::Survival.name()).unwrap();
    let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(138);a.base_seed=138;a.inactive.clear();a.current_world=Some(entry.clone());a.eco=None;
    a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for x in 5..=12{for z in 5..=13{a.world.set_block_quiet(IVec3::new(x,149,z),STONE);}}
    let pos=Vec3::new(8.5,150.,8.5);let home=IVec3::new(9,150,8);
    a.spawn=pos+Vec3::new(0.,0.,2.5);a.world_spawn=a.spawn;a.player=Player::new(a.spawn);
    a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;
    a.streamer.prime(&mut a.world,ChunkPos::new(0,0),0);
    let mut m=Mob::new(MobKind::ZombieVillager,pos,987);let id=m.id;m.home_center=Some(home);assert!(m.villager.is_none());a.mobs.push(m);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_GOLDEN_APPLE,2));
    let idx=a.mobs.iter().position(|m|m.id==id).unwrap();
    a.use_right(true);assert!(a.mobs[idx].villager.is_none());assert_eq!(a.survival.inventory.count_item(ITEM_GOLDEN_APPLE),2);
    a.mobs[idx].effects.apply(EffectKind::Weakness,0,30.);
    a.use_right(true);let clock=a.mobs[idx].resident_cure.unwrap();assert!((3600..=6000).contains(&clock.ticks()));
    assert_eq!(a.mobs[idx].kind,MobKind::ZombieVillager);assert_eq!(a.mobs[idx].cure_timer,0.);assert_eq!(a.mobs[idx].home_center,Some(home));
    assert_eq!(a.mobs[idx].villager.unwrap().profession,None);assert_eq!(a.survival.inventory.count_item(ITEM_GOLDEN_APPLE),1);
    assert_eq!(a.audio.drain_test_events().into_iter().filter(|s|*s==Sound::ZombieVillagerCure).count(),1);
    for _ in 0..20{a.tick_resident_cures();}
    let remaining=a.mobs[idx].resident_cure.unwrap().ticks();assert_eq!(remaining,clock.ticks()-20);
    assert!(a.save_game(),"{}",a.error_message);
    let bytes=std::fs::read(&entry.save_path).unwrap();assert_eq!(save::save_version_of(&bytes),Some(u32::from_le_bytes(*b"ZCR1")));
    let mut b=App::build(AudioEngine::silent_for_test);b.current_world=Some(entry.clone());b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    b.screen=ShellScreen::Playing;b.eco=None;
    let idx=b.mobs.iter().position(|m|m.id==id).unwrap();assert_eq!(b.mobs[idx].resident_cure.unwrap().ticks(),remaining);
    assert_eq!(b.mobs[idx].home_center,Some(home));
    for _ in 0..remaining{b.tick_resident_cures();}
    assert_eq!(b.mobs[idx].kind,MobKind::Villager);assert_eq!(b.mobs[idx].id,id);assert_eq!(b.mobs[idx].villager.unwrap().profession,None);
    assert_eq!(b.audio.drain_test_events().into_iter().filter(|s|*s==Sound::ZombieVillagerConverted).count(),1);
    assert!(b.save_game(),"{}",b.error_message);b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    let healed=b.mobs.iter().find(|m|m.id==id).unwrap();assert_eq!(healed.kind,MobKind::Villager);assert!(healed.resident_cure.is_none());assert_eq!(healed.home_center,Some(home));
    println!("GENERIC_CURE_NATIVE_APP_OK ordinary_actor=1 no_weakness_no_enrol=1 debit_once=1 old_timer_zero=1 native_reopens=2 original_home=1");
}
