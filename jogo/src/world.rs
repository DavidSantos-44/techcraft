//! Mundo: conjunto de chunks + acesso por coordenada de mundo.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use crate::dimension::Dimension;
use crate::end_city_scene::EndCityWorkerPlan;
use crate::light;
use crate::math::{IVec3,Vec3};

/// Mudança no mundo que invalida âncoras derivadas (copas de
/// partículas ambientes): edição de bloco ou descarregamento de
/// chunk. O render drena a cada frame e invalida só as entradas
/// afetadas, sem segunda varredura — sem isso, âncora de folha
/// quebrada/tapada/descarregada seguia elegível até o próximo
/// tick de coleta a 4 Hz (~250 ms; revisão do dot na v14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MudancaMundo {
    Edicao(IVec3),
    ChunkDescarregado(ChunkPos),
}

/// Teto do registro entre drenagens: estourou, quem drena recebe
/// o sinal e descarta as âncoras inteiras (coleta refeita no
/// próximo tick) em vez de crescer sem limite em lote de fluidos.
const MAX_MUDANCAS: usize = 16384;

const LIGHT_SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
type LightDraft = (Vec<u8>, Vec<u8>);
type LightBorders = [Vec<(u8, u8)>; 4];

#[derive(Clone, Copy)]
enum FirstPass<'a> {
    Complete(&'a HashMap<ChunkPos, LightDraft>),
    Borders(&'a HashMap<ChunkPos, LightBorders>),
}

#[derive(Clone, Copy)]
enum BorderDraft<'a> {
    Live,
    Complete(&'a LightDraft),
    Face(&'a [(u8, u8)]),
}

fn light_faces(chunk: &Chunk, group: &HashSet<ChunkPos>) -> LightBorders {
    let sky = chunk.sky_light();
    let block = chunk.block_light();
    let n = CHUNK_SIZE as usize;
    std::array::from_fn(|side| {
        // A face de índice d é lida por quem tem este chunk na direção d.
        let (dx, dz) = LIGHT_SIDES[side];
        if !group.contains(&chunk.pos.offset(-dx, -dz)) {
            return Vec::new();
        }
        let (start, stride) = match side {
            0 => (0, n),
            1 => (n - 1, n),
            2 => (0, 1),
            _ => ((n - 1) * n, 1),
        };
        let mut face = Vec::with_capacity(n * WORLD_HEIGHT as usize);
        for y in 0..WORLD_HEIGHT as usize {
            let row = y * n * n + start;
            for t in 0..n {
                let i = row + t * stride;
                face.push((sky[i], block[i]));
            }
        }
        face
    })
}

pub struct World {
    #[cfg(feature="qa-composter-common-native")]
    pub(crate) common_composters:crate::composter_common::Book,
    #[cfg(any(all(test,feature="qa-composter-app"),feature="qa-composter-runtime"))]
    pub(crate) qa_composter:Option<crate::composter_rack::Rack>,
    #[cfg(any(all(test,feature="qa-chiseled-bookshelf-app"),feature="qa-chiseled-bookshelf-runtime"))]
    pub(crate) qa_shelf:Option<crate::chiseled_bookshelf_app_carrier::State>,
    #[cfg(feature="qa-chiseled-bookshelf-multi-app")]
    pub(crate) qa_shelves_multi:Option<crate::chiseled_bookshelf_app_carrier::multi_qa::Multi>,
    /// Cerco à vila (porte PR #156): presságio, ondas, herói.
    pub cerco: crate::cerco::Estado,
    /// Condutores oceânicos registrados (condutor.rs): posições
    /// alimentadas por edição/inserção de chunk, sem varredura.
    pub condutores: crate::condutor::Estado,
    #[cfg(feature="qa-camaras")]
    pub camaras: crate::camara_desafio::Estado,
    #[cfg(feature="qa-cidade-ancestral")]
    pub cidade: crate::cidade_ancestral::Estado,
    #[cfg(feature="qa-masmorra")] pub masmorra:crate::masmorra::Estado,
    #[cfg(feature="qa-tridente")] pub tridente:crate::tridente::Estado,
    #[cfg(feature="qa-aldeia")] pub aldeia:crate::aldeia_zumbi::Estado,
    /// Seed de geração **desta** dimensão (derivada da seed base).
    pub seed: u64,
    /// Qual dimensão este mundo é (principal ou infernal).
    pub dimension: Dimension,
    pub registry: BlockRegistry,
    /// Ativado só pela bancada que grava VRC2; mundo legado fica None.
    pub restock_clock: Option<crate::village_restock::DayStamp>,
    #[cfg(feature="qa-native-world-clock")] pub(crate) native_clock:Option<crate::native_world_clock::Clock>,
    #[cfg(feature="qa-slime-occupation-native")] pub(crate) engine_occupation:Option<crate::slime_population::EngineOccupation>,
    /// Inventário privado e lavoura somente no mundo QA marcado.
    pub villager_farm:Option<crate::villager_farm::FarmState>,
    /// Reprodução de aldeão QA exclusivamente em mundo V84 marcado.
    pub villager_breed:Option<crate::villager_breed::BreedState>,
    chunks: HashMap<ChunkPos, Chunk>,
    // Estado visual derivado do combustível, não vai para o save.
    // Único visualizador local; estado derivado, nunca serializado.
    open_barrel: Option<IVec3>,
    lit_furnace_cells: HashMap<ChunkPos, Vec<[i32; 3]>>,
    end_city_plan: Option<Arc<EndCityWorkerPlan>>,
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    end_java_sync:Option<Arc<crate::end_city_scene::region_cache_qa::Resolver>>,
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    end_java_sync_pending:HashMap<ChunkPos,Arc<EndCityWorkerPlan>>,
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    end_java_sync_error:Option<(ChunkPos,String)>,
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    end_java_scratch:Option<Box<Chunk>>,
    chorus_pending_support: HashMap<ChunkPos,Vec<IVec3>>,
    // Cópia validada, atualizada só ao salvar/carregar curral.
    // Vazio para saves antigos e para mundo sem animais persistentes.
    farm_archive: Vec<u8>,
    #[cfg(feature="qa-goat-cooldown-profile")] pub(crate) goat_cooldowns:Vec<crate::mobs_restantes::goat_cooldown_archive::Record>,
    #[cfg(feature="qa-goat-ram-memory-profile")] pub(crate) goat_ram_memories:Vec<crate::mobs_restantes::goat_ram_memory_archive::Record>,
    pig_saddle_ids: Vec<u64>,
    wolf_archive:Vec<crate::wolf::WolfRecord>,
    armadillo_archive:Vec<crate::armadillo::ArmadilloRecord>,
    #[cfg(feature="qa-armadillo-scute-archive")]
    armadillo_scute_archive:Vec<crate::armadillo_scute::Record>,
    witch_archive:Vec<crate::witch::Record>,
    #[cfg(feature="qa-hut-cat-native")] hut_cat_archive:Vec<crate::hut_cat_native::Record>,
    #[cfg(feature="qa-endermite-ordinary")] ordinary_endermite_archive:Vec<crate::endermite_ordinary::Record>,
    #[cfg(feature="qa-ocelot-profile")] ocelot_records:Vec<crate::ocelot_record::Record>,
    #[cfg(feature="qa-ocelot-breed-profile")] ocelot_lifecycles:Vec<crate::ocelot_lifecycle::Record>,
    #[cfg(feature="qa-parrot-archive")] parrot_archive:Vec<crate::parrot_archive::Record>,
    #[cfg(feature="qa-pearl-ordinary-archive")] native_pearl_archive:Option<crate::pearl_ordinary_core::Snapshot>,
    slime_archive:Vec<crate::slime::Record>,
    husk_archive:Vec<crate::husk::Record>,
    cave_spider_archive:Vec<crate::cave_spider::Record>,
    stray_archive:Vec<crate::tipped_arrow::StrayRecord>,
    // Instantâneo do chão por dimensão, separado da lista viva da casca.
    drop_archive: Vec<crate::drops::DroppedItem>,
    orb_archive: Vec<crate::drops::XpOrb>,
    boat_archive: Vec<crate::boat::BoatRecord>,
    horse_archive: Vec<crate::horse::HorseRecord>,
    #[cfg(feature="qa-horse-life-native")] horse_life_archive:Option<crate::horse_breeding::Archive>,
    #[cfg(feature="qa-equine-cargo-profile")] equine_archive:Vec<crate::equine_cargo::Record>,
    #[cfg(feature="qa-skeleton-trap-profile")] skeleton_trap_archive:crate::horse::TrapArchive,
    #[cfg(feature="qa-skeleton-trap-gear-profile")] skeleton_gear_archive:Vec<crate::horse::skeleton_equipment::GearRecord>,
    cart_archive: Vec<crate::minecart::CartRecord>,
    cod_archive: Vec<crate::cod::CodRecord>,
    squid_archive:Vec<crate::squid::SquidRecord>,
    campfire_archive: Vec<crate::campfire::CampfireRecord>,
    pub bees:crate::bee::Colony,
    falling_archive: Vec<crate::falling_blocks::FallRecord>,
    item_frames: Vec<crate::item_frame::ItemFrame>,
    paintings: Vec<crate::painting::Painting>,
    sign_texts:HashMap<IVec3,crate::sign::SignText>,
    // Cor da vela/bolo com vela por posicao (so cor tingida;
    // ausencia = sem cor) e conjunto das acesas p/ chama visual.
    candle_colors:HashMap<IVec3,u8>,
    lit_candles:std::collections::HashSet<IVec3>,
    // Cobre: cera + oxidação da porta/alçapão por posição (byte
    // em cobre.rs; ausência = padrão), para-raios colocados e
    // pendentes de atraso/pulso. Estado vai no envelope v119.
    pub(crate) cobre_estados:HashMap<IVec3,u8>,
    pub(crate) para_raios:HashSet<IVec3>,
    pub(crate) cobre_pendentes:Vec<crate::cobre::Pendente>,
    pub(crate) cobre_relogio:f32,
    // Cordas arquivadas p/ save (mob amarrado + ancora).
    leash_archive:Vec<crate::vela_corda::LeashRecord>,
    pub(crate) observers:crate::observer::ObserverQueue,
    armor_stands:Vec<crate::armor_stand::Stand>,
    pub(crate) dispensers:crate::dispenser::Machines,
    #[cfg(feature="qa-spawn-egg-spawner-profile")]
    pub(crate) egg_spawner_clocks:std::collections::BTreeMap<(i32,i32,i32),crate::egg_spawner_clock::Clock>,
    #[cfg(feature="experimental-jukebox")]
    pub(crate) jukeboxes:crate::jukebox::Jukeboxes,
    #[cfg(feature="experimental-jukebox")]
    pub(crate) jukebox_catalog:crate::jukebox::SongCatalog,
    #[cfg(feature="experimental-jukebox")]
    jukebox_removals:Vec<(IVec3,crate::jukebox::Ejected)>,
    ship_treasures: Vec<crate::ship_treasure::ShipTreasure>,
    // Revisões dos relights externos à fila de fluido. Uma ausência
    // tem None; reinserir nunca reutiliza a revisão do chunk anterior.
    external_light_revisions: HashMap<ChunkPos, u64>,
    next_light_revision: u64,
    arrival_light_remesh:std::collections::BTreeSet<ChunkPos>,
    #[cfg(feature="qa-light-boundary-closure")]
    light_repair_pending: std::collections::BTreeSet<ChunkPos>,
    #[cfg(feature="qa-light-boundary-closure")]
    light_repair_touched: std::collections::BTreeSet<ChunkPos>,
    mudancas: Vec<MudancaMundo>,
    mudancas_estouraram: bool,
}

impl World {
    /// Mundo principal com a seed base.
    pub fn new(seed: u64) -> Self {
        Self::new_dimension(seed, Dimension::Overworld)
    }

    /// Mundo de uma dimensão, com a seed derivada da seed base.
    pub fn new_dimension(base_seed: u64, dimension: Dimension) -> Self {
        Self {
            #[cfg(any(all(test,feature="qa-composter-app"),feature="qa-composter-runtime"))]
            qa_composter:None,
            #[cfg(feature="qa-composter-common-native")]
            common_composters:Default::default(),
            #[cfg(any(all(test,feature="qa-chiseled-bookshelf-app"),feature="qa-chiseled-bookshelf-runtime"))]
            qa_shelf:None,
            #[cfg(feature="qa-chiseled-bookshelf-multi-app")]
            qa_shelves_multi:None,
            #[cfg(feature="qa-masmorra")]
            masmorra:Default::default(),
            #[cfg(feature="qa-tridente")]
            tridente:Default::default(),
            seed: dimension.seed_for(base_seed),
            cerco: Default::default(),
            condutores: Default::default(),
            #[cfg(feature="qa-aldeia")] aldeia:Default::default(),
            dimension,
            registry: BlockRegistry::new(),
            restock_clock: None,
            #[cfg(feature="qa-native-world-clock")] native_clock:None,
            #[cfg(feature="qa-slime-occupation-native")] engine_occupation:None,
            villager_farm:None,
            villager_breed:None,
            chunks: HashMap::new(),
            open_barrel: None,
            lit_furnace_cells: HashMap::new(),
            end_city_plan: None,
            #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
            end_java_sync:None,
            #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
            end_java_sync_pending:HashMap::new(),
            #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
            end_java_sync_error:None,
            #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
            end_java_scratch:None,
            chorus_pending_support: HashMap::new(),
            farm_archive: Vec::new(),
            #[cfg(feature="qa-goat-cooldown-profile")] goat_cooldowns:Vec::new(),
            #[cfg(feature="qa-goat-ram-memory-profile")] goat_ram_memories:Vec::new(),
            pig_saddle_ids:Vec::new(),
            wolf_archive:Vec::new(),
            armadillo_archive:Vec::new(),
            #[cfg(feature="qa-armadillo-scute-archive")] armadillo_scute_archive:Vec::new(),
            #[cfg(feature="qa-camaras")]
            camaras: Default::default(),
            #[cfg(feature="qa-cidade-ancestral")]
            cidade: Default::default(),
            witch_archive:Vec::new(),
            #[cfg(feature="qa-hut-cat-native")] hut_cat_archive:Vec::new(),
            #[cfg(feature="qa-endermite-ordinary")] ordinary_endermite_archive:Vec::new(),
            #[cfg(feature="qa-ocelot-profile")] ocelot_records:Vec::new(),
            #[cfg(feature="qa-ocelot-breed-profile")] ocelot_lifecycles:Vec::new(),
            #[cfg(feature="qa-parrot-archive")] parrot_archive:Vec::new(),
            #[cfg(feature="qa-pearl-ordinary-archive")] native_pearl_archive:None,
            slime_archive:Vec::new(),husk_archive:Vec::new(),cave_spider_archive:Vec::new(),stray_archive:Vec::new(),
            drop_archive: Vec::new(),
            orb_archive: Vec::new(),
            boat_archive: Vec::new(),
            horse_archive: Vec::new(),
            #[cfg(feature="qa-horse-life-native")] horse_life_archive:None,
            #[cfg(feature="qa-equine-cargo-profile")] equine_archive:Vec::new(),
            #[cfg(feature="qa-skeleton-trap-profile")] skeleton_trap_archive:Default::default(),
            #[cfg(feature="qa-skeleton-trap-gear-profile")] skeleton_gear_archive:Vec::new(),
            cart_archive: Vec::new(),
            cod_archive: Vec::new(),
            squid_archive:Vec::new(),
            campfire_archive: Vec::new(),
            bees:Default::default(),
            falling_archive: Vec::new(),
            item_frames: Vec::new(),
            paintings: Vec::new(),
            sign_texts:HashMap::new(),
            candle_colors:HashMap::new(),
            lit_candles:std::collections::HashSet::new(),
            cobre_estados:HashMap::new(),
            para_raios:HashSet::new(),
            cobre_pendentes:Vec::new(),
            cobre_relogio:0.0,
            leash_archive:Vec::new(),
            observers:Default::default(),
            armor_stands:Vec::new(),
            dispensers:Default::default(),
            #[cfg(feature="qa-spawn-egg-spawner-profile")] egg_spawner_clocks:Default::default(),
            #[cfg(feature="experimental-jukebox")]
            jukeboxes:Default::default(),
            #[cfg(feature="experimental-jukebox")]
            jukebox_catalog:Default::default(),
            #[cfg(feature="experimental-jukebox")]
            jukebox_removals:Vec::new(),
            ship_treasures: Vec::new(),
            external_light_revisions: HashMap::new(),
            next_light_revision: 0,
            arrival_light_remesh:Default::default(),
            #[cfg(feature="qa-light-boundary-closure")]
            light_repair_pending: Default::default(),
            #[cfg(feature="qa-light-boundary-closure")]
            light_repair_touched: Default::default(),
            mudancas: Vec::new(),
            mudancas_estouraram: false,
        }
    }

    /// Liga o perfil antes da primeira geração, ou logo após reabrir
    /// um save opt-in. Chunks editados do save são autoritativos.
    pub(crate) fn has_ship_only_progression(&self) -> bool {
        self.end_city_plan.as_ref().is_some_and(|plan| plan.ship_rewards_only())
    }

    pub(crate) fn bind_end_city_plan(&mut self, plan: Arc<EndCityWorkerPlan>) -> bool {
        if self.dimension != Dimension::Final || !plan.matches_seed(self.seed) {
            return false;
        }
        if let Some(current) = &self.end_city_plan {
            return Arc::ptr_eq(current, &plan);
        }
        if self.chunks.values().any(|chunk| !chunk.edited) {
            return false;
        }
        for pos in plan.marker_chunks() {
            plan.install_markers_on_arrival(pos, self);
        }
        self.end_city_plan = Some(plan);
        true
    }

    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn matches_end_city_plan(&self,plan:&Arc<EndCityWorkerPlan>)->bool{
        self.end_city_plan.as_ref().is_some_and(|p|Arc::ptr_eq(p,plan))
    }

    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn bind_java_sync(&mut self,resolver:Arc<crate::end_city_scene::region_cache_qa::Resolver>,profile:&Arc<EndCityWorkerPlan>)->bool{
        if self.dimension!=Dimension::Final||!self.matches_end_city_plan(profile)||!resolver.matches_java_seed(self.seed){return false;}
        if let Some(current)=&self.end_java_sync{return Arc::ptr_eq(current,&resolver);}
        self.end_java_sync=Some(resolver);true
    }
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn matches_java_sync(&self,resolver:&Arc<crate::end_city_scene::region_cache_qa::Resolver>)->bool{
        self.end_java_sync.as_ref().is_some_and(|p|Arc::ptr_eq(p,resolver))
    }
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn java_sync_pending_count(&self)->usize{self.end_java_sync_pending.len()}
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
        pub(crate) fn java_sync_error(&self)->Option<&(ChunkPos,String)>{self.end_java_sync_error.as_ref()}
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn fail_java_sync(&mut self,pos:ChunkPos,err:String){if self.end_java_sync_error.is_none(){self.end_java_sync_error=Some((pos,err));}}
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn java_sync_pending(&mut self)->Vec<(ChunkPos,Arc<EndCityWorkerPlan>)>{
        let mut pending=std::mem::take(&mut self.end_java_sync_pending).into_iter().collect::<Vec<_>>();pending.sort_unstable_by_key(|(p,_)|*p);pending
    }
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    fn try_java_sync_chunk(&mut self,pos:ChunkPos)->bool{
        if self.end_java_sync_error.is_some(){return false;}
        if self.contains_chunk(pos){return true;}
        let Some(resolver)=self.end_java_sync.as_ref().cloned()else{return false;};
        let (chunk,plan)=match resolver.chunk(pos){Ok(r)=>r,Err(err)=>{self.fail_java_sync(pos,format!("{err:?}"));return false;}};
        if plan.as_ref().is_some_and(|p|!p.java_legacy_markers_fit(self)){
            self.fail_java_sync(pos,"Limite legado de molduras ou baús".into());return false;
        }
        if let Some(owner)=&plan{
            if self.end_java_sync_pending.len()>=256{self.fail_java_sync(pos,"Fila síncrona de marcadores cheia".into());return false;}
            self.insert_chunk(chunk);owner.install_markers_on_arrival(pos,self);self.end_java_sync_pending.insert(pos,Arc::clone(owner));
        }else{self.insert_chunk(chunk);}
        true
    }

    // Só posições derivadas de edição real entram na fila, nunca todos
    // os blocos da borda. A fila fica na instância da dimensão.
    pub(crate) fn defer_chorus_support(&mut self, chunk: ChunkPos, flower: IVec3) {
        if self.chorus_pending_support.len()>=64&&!self.chorus_pending_support.contains_key(&chunk) {
            return; // Prefere esperar uma nova edição a apagar sem dados.
        }
        let list=self.chorus_pending_support.entry(chunk).or_default();
        if list.len()<64&&!list.contains(&flower) { list.push(flower); }
    }

    pub(crate) fn take_chorus_support(&mut self, at: ChunkPos) -> Vec<IVec3> {
        self.chorus_pending_support.remove(&at).unwrap_or_default()
    }

    fn register_end_city_arrival(&mut self, pos: ChunkPos) {
        if let Some(plan) = self.end_city_plan.as_ref().cloned() {
            if plan.has_markers_near(pos) {
                plan.install_markers_on_arrival(pos, self);
            }
        }
    }

    /// Aceita resultado de geração somente se um portal/streaming ainda
    /// não trouxe o chunk: nunca sobrescreve blocos editados residentes.
    pub fn insert_generated_chunk(&mut self, chunk: Chunk) -> bool {
        if self.contains_chunk(chunk.pos) {
            return false;
        }
        self.insert_chunk(chunk);
        true
    }

    pub fn ship_treasures(&self) -> &[crate::ship_treasure::ShipTreasure] {
        &self.ship_treasures
    }

    /// Só o gerador explícito do navio pode registrar um marcador.
    pub fn register_ship_treasure(&mut self,marker:IVec3)->bool {
        let Some(record)=crate::ship_treasure::ShipTreasure::for_marker(self,marker) else { return false; };
        if self.ship_treasures.len()>=crate::ship_treasure::MAX_SHIP_TREASURES {
            return false;
        }
        match self.ship_treasures.binary_search_by_key(&(record.at.x,record.at.y,record.at.z),|r|(r.at.x,r.at.y,r.at.z)) {
            Ok(_) => false,
            Err(i) => { self.ship_treasures.insert(i,record); true }
        }
    }

    pub(crate) fn restore_ship_treasures(&mut self, list:Vec<crate::ship_treasure::ShipTreasure>)->bool {
        if self.dimension!=Dimension::Final || list.len()>crate::ship_treasure::MAX_SHIP_TREASURES
            || !list.iter().all(|r|r.valid())
            || list.windows(2).any(|w|(w[0].at.x,w[0].at.y,w[0].at.z)>=(w[1].at.x,w[1].at.y,w[1].at.z)) {
            return false;
        }
        self.ship_treasures=list;
        true
    }

    pub(crate) fn resolve_ship_treasure(&mut self, at:IVec3) {
        if let Ok(i)=self.ship_treasures.binary_search_by_key(&(at.x,at.y,at.z),|r|(r.at.x,r.at.y,r.at.z)) {
            self.ship_treasures[i].resolved=true;
        }
    }

    pub fn armor_stands(&self)->&[crate::armor_stand::Stand]{&self.armor_stands}
    pub fn armor_stands_mut(&mut self)->&mut Vec<crate::armor_stand::Stand>{&mut self.armor_stands}
    pub fn place_armor_stand_qa(&mut self,s:crate::armor_stand::Stand,player:crate::math::Aabb)->bool{
        let b=s.aabb();if !crate::armor_stand::qa_scope(self)||self.armor_stands.len()>=crate::armor_stand::MAX_STANDS
            ||!crate::armor_stand::clear_box(self,b)||b.intersects(player)||self.armor_stands.iter().any(|a|a.aabb().intersects(b)){return false;}
        self.armor_stands.push(s);true
    }
    pub fn restore_armor_stands(&mut self,rows:Vec<crate::armor_stand::Stand>,reg:&crate::item::ItemRegistry)->bool{
        if rows.len()>crate::armor_stand::MAX_STANDS||rows.iter().any(|s|!s.valid(reg)){return false;}
        self.armor_stands=rows;true
    }
    pub fn tick_armor_stands_qa(&mut self,dt:f32){
        if self.armor_stands.is_empty(){return;}
        let mut stands=std::mem::take(&mut self.armor_stands);
        for s in &mut stands{if self.is_resident(s.pos.block_pos()){s.hit_window=s.hit_window.saturating_sub(1);s.tick_fall_qa(self,dt);}}
        self.armor_stands=stands;
    }
    pub fn sign_texts(&self)->&HashMap<IVec3,crate::sign::SignText>{&self.sign_texts}
    /// Cor tingida da vela/bolo com vela na posicao (`None` = sem cor).
    pub fn candle_color(&self,at:IVec3)->Option<crate::dye_palette::DyeColor>{
        self.candle_colors.get(&at).and_then(|&n|crate::dye_palette::DyeColor::ALL.get(n as usize).copied())
    }
    pub fn set_candle_color(&mut self,at:IVec3,color:Option<crate::dye_palette::DyeColor>){
        match color{
            Some(c) if crate::vela_corda::has_candle_color(self.get_block(at))=>{
                self.candle_colors.insert(at,c as u8);
            }
            _=>{self.candle_colors.remove(&at);}
        }
    }
    pub fn candle_colors(&self)->&HashMap<IVec3,u8>{&self.candle_colors}
    pub fn restore_candle_colors(&mut self,colors:HashMap<IVec3,u8>){
        self.candle_colors=colors.into_iter()
            .filter(|(at,n)|*n<16&&crate::vela_corda::has_candle_color(self.get_block(*at)))
            .collect();
    }
    /// Posicoes de vela acesa (chama visual; conjunto pequeno).
    pub fn lit_candles(&self)->&std::collections::HashSet<IVec3>{&self.lit_candles}
    pub fn rebuild_lit_candles(&mut self){
        // Apos carregar save: varre so chunks editados residentes.
        self.lit_candles.clear();
        let mut found=Vec::new();
        for (cp,chunk) in &self.chunks{
            if !chunk.edited{continue;}
            for y in 0..WORLD_HEIGHT{for lz in 0..CHUNK_SIZE{for lx in 0..CHUNK_SIZE{
                if crate::vela_corda::is_lit_candle(chunk.get(lx,y,lz)){
                    found.push(IVec3::new(cp.x*CHUNK_SIZE+lx,y,cp.z*CHUNK_SIZE+lz));
                }
            }}}
        }
        self.lit_candles.extend(found);
    }
    pub fn leash_archive(&self)->&[crate::vela_corda::LeashRecord]{&self.leash_archive}
    pub fn set_leash_archive(&mut self,records:Vec<crate::vela_corda::LeashRecord>){
        self.leash_archive=records;
    }
    pub fn take_leash_archive(&mut self)->Vec<crate::vela_corda::LeashRecord>{
        std::mem::take(&mut self.leash_archive)
    }
    pub fn valid_sign_records(&self)->bool{
        self.sign_texts.len()<=crate::sign::MAX_SIGNS&&self.sign_texts.iter().all(|(p,t)|
            self.is_resident(*p)&&crate::sign::SignPose::from_id(self.get_block(*p)).is_some()&&t.valid())
    }
    pub fn place_sign(&mut self,at:IVec3,pose:crate::sign::SignPose)->bool{
        self.place_sign_species(at,pose,false)
    }
    pub fn place_sign_species(&mut self,at:IVec3,pose:crate::sign::SignPose,pale:bool)->bool{
        if matches!(pose,crate::sign::SignPose::Hanging(_))&&!crate::hanging_sign::qa_scope(self){return false;}
        if self.sign_texts.len()>=crate::sign::MAX_SIGNS||!self.is_resident(at)||!self.get_block(at).is_air()||!pose.supported(self,at){return false;}
        self.set_block(at,pose.id_species(pale));true
    }
    pub fn set_sign_text(&mut self,at:IVec3,id:BlockId,side:usize,text:[String;4])->bool{
        if side>1||self.get_block(at)!=id||crate::sign::SignPose::from_id(id).is_none()
            ||!text.iter().all(|s|crate::sign::valid_line(s)){return false;}
        if let Some(sign)=self.sign_texts.get_mut(&at){if sign.waxed{return false;}sign.sides[side]=text;true}else{false}
    }
    pub fn apply_sign_style(&mut self,at:IVec3,side:usize,action:crate::sign::StyleAction)->bool{
        if !self.is_resident(at)||crate::sign::SignPose::from_id(self.get_block(at)).is_none(){return false;}
        self.sign_texts.get_mut(&at).is_some_and(|s|s.apply(side,action))
    }
    pub(crate) fn restore_sign_style(&mut self,at:IVec3,styles:[crate::sign::SignStyle;2],waxed:bool)->bool{
        let Some(s)=self.sign_texts.get_mut(&at)else{return false;};
        s.styles=styles;s.waxed=waxed;true
    }
    pub(crate) fn restore_sign_texts(&mut self,texts:HashMap<IVec3,crate::sign::SignText>)->bool{
        if texts.len()>crate::sign::MAX_SIGNS||texts.iter().any(|(p,t)|
            !self.is_resident(*p)||crate::sign::SignPose::from_id(self.get_block(*p)).is_none()||!t.valid()){return false;}
        self.sign_texts=texts;true
    }
    pub fn unsupported_signs(&self,edited:Option<IVec3>)->Vec<IVec3>{
        self.sign_texts.keys().copied().filter(|p|{
            let Some(pose)=crate::sign::SignPose::from_id(self.get_block(*p))else{return false;};
            if let crate::sign::SignPose::Hanging(h)=pose{return h.lost_support_qa(self,*p,edited);}
            !edited.is_some_and(|e|e!=pose.support(*p))&&self.is_resident(pose.support(*p))&&!pose.supported(self,*p)
        }).collect()
    }
    pub fn paintings(&self)->&[crate::painting::Painting]{&self.paintings}
    pub fn place_painting(&mut self,p:crate::painting::Painting)->bool{
        if self.paintings.len()>=crate::painting::MAX_PAINTINGS||!p.supported(self)
            ||self.paintings.iter().any(|q|q.bounds().intersects(p.bounds()))
            ||self.item_frames.iter().any(|f|f.state!=crate::item_frame::FrameState::Removed&&f.bounds().intersects(p.bounds())){return false;}
        self.paintings.push(p);true
    }
    pub(crate) fn restore_paintings(&mut self,mut rows:Vec<crate::painting::Painting>)->bool{
        if rows.len()>crate::painting::MAX_PAINTINGS{return false;}
        let mut accepted:Vec<crate::painting::Painting>=Vec::with_capacity(rows.len());
        rows.sort_by_key(|p|(p.at.x,p.at.y,p.at.z,p.facing));
        for p in rows{
            if !p.valid()||p.all_resident(self)&&!p.supported(self)
                ||accepted.iter().any(|q|q.bounds().intersects(p.bounds()))
                ||self.item_frames.iter().any(|f|f.state!=crate::item_frame::FrameState::Removed&&f.bounds().intersects(p.bounds())){return false;}
            accepted.push(p);
        }
        self.paintings=accepted;true
    }
    pub fn remove_painting(&mut self,p:&crate::painting::Painting)->Option<crate::painting::Painting>{
        let i=self.paintings.iter().position(|q|q==p)?;
        Some(self.paintings.remove(i))
    }
    pub fn prune_paintings(&mut self)->Vec<crate::painting::Painting>{
        let mut lost=Vec::new();let mut i=0;
        while i<self.paintings.len(){
            if self.paintings[i].all_resident(self)&&!self.paintings[i].supported(self){
                lost.push(self.paintings.remove(i));
            }else{i+=1;}
        }
        lost
    }
    pub fn item_frames(&self) -> &[crate::item_frame::ItemFrame] {
        &self.item_frames
    }
    /// Aplica a variante do envelope v54 a um único registro FRM2.
    /// Recusa marcadores do navio, duplicações e identidades ausentes.
    pub(crate) fn restore_glow_frame(&mut self,at:IVec3,facing:u8)->bool{
        if let Some(f)=self.item_frames.iter_mut().find(|f|f.at==at&&f.facing==facing&&!f.ship_marker&&!f.glow){
            f.glow=true;return true;
        }
        false
    }

    /// Marcador do navio: nunca recria loot após retirar ou quebrar.
    pub fn register_ship_frame(&mut self, frame: crate::item_frame::ItemFrame) -> bool {
        use crate::item_frame::{FrameState,MAX_FRAMES};
        if self.dimension != Dimension::Final || !frame.valid() || !frame.ship_marker
            || frame.state != FrameState::Elytra || self.item_frames.len() >= MAX_FRAMES
            || !frame.is_supported(self)
            || self.paintings.iter().any(|p|p.bounds().intersects(frame.bounds()))
            || self.item_frames.iter().any(|f| f.ship_marker&&f.at==frame.at
                || f.state!=FrameState::Removed&&f.bounds().intersects(frame.bounds())) {
            return false;
        }
        self.item_frames.push(frame);
        true
    }

    pub fn place_item_frame(&mut self, frame:crate::item_frame::ItemFrame)->bool {
        use crate::item_frame::{FrameState,MAX_FRAMES};
        if frame.ship_marker || frame.state!=FrameState::Empty || !frame.valid()
            || self.item_frames.len()>=MAX_FRAMES || !frame.is_supported(self)
            || self.paintings.iter().any(|p|p.bounds().intersects(frame.bounds()))
            || self.item_frames.iter().any(|f|f.state!=FrameState::Removed&&f.bounds().intersects(frame.bounds())){
            return false;
        }
        self.item_frames.push(frame);
        true
    }

    pub(crate) fn restore_item_frames(&mut self, frames: Vec<crate::item_frame::ItemFrame>) -> bool {
        use crate::item_frame::{MAX_FRAMES,FrameState};
        let mut active=std::collections::HashSet::new();
        let mut ship_markers=std::collections::HashSet::new();
        let registry=crate::item::ItemRegistry::new();
        if frames.len()>MAX_FRAMES || !frames.iter().all(|f|f.valid()
            && (!f.ship_marker || self.dimension==Dimension::Final&&ship_markers.insert(f.at))
            && (f.state==FrameState::Removed || active.insert((f.at,f.facing)))
            && f.content.is_none_or(|stack|crate::item::persistable_stack(stack,&registry))) {
            return false;
        }
        // Molduras na mesma célula só podem ocupar faces sem interseção.
        let mut per_cell:std::collections::HashMap<IVec3,Vec<crate::item_frame::ItemFrame>>=std::collections::HashMap::new();
        for &frame in &frames {
            if frame.state==FrameState::Removed {continue;}
            let cell=per_cell.entry(frame.at).or_default();
            if cell.iter().any(|f|f.bounds().intersects(frame.bounds())) {return false;}
            cell.push(frame);
        }
        self.item_frames=frames;
        true
    }

    fn frame_index(&self, frame:crate::item_frame::ItemFrame)->Option<usize> {
        self.item_frames.iter().position(|&f|f==frame && f.state!=crate::item_frame::FrameState::Removed && f.is_supported(self))
    }

    pub fn insert_frame_item(&mut self, frame:crate::item_frame::ItemFrame, mut stack:crate::item::ItemStack, items:&crate::item::ItemRegistry)->bool {
        use crate::item_frame::FrameState;
        if frame.state!=FrameState::Empty || stack.count==0 || stack.shulker_box.is_some()||stack.hive_payload.is_some()&&stack.count!=1{return false;}
        stack.count=1;
        if !crate::item::persistable_stack(stack,items){return false;}
        let Some(index)=self.frame_index(frame) else {return false;};
        self.item_frames[index].state=FrameState::Displayed;
        self.item_frames[index].content=Some(stack);
        true
    }

    pub fn rotate_frame_item(&mut self,frame:crate::item_frame::ItemFrame)->bool {
        if !frame.occupied(){return false;}
        let Some(index)=self.frame_index(frame) else {return false;};
        self.item_frames[index].rotation=(frame.rotation+1)%8;
        true
    }

    // Retorno consistente: snapshot anterior ao golpe. Se cheio, retira
    // só conteúdo; se vazio, remove entidade mas conserva tombstone navio.
    pub fn attack_item_frame(&mut self,frame:crate::item_frame::ItemFrame)->Option<crate::item_frame::ItemFrame>{
        self.damage_item_frame(frame,false)
    }

    /// Golpes não explosivos retiram apenas o conteúdo; a explosão
    /// remove a entidade, mesmo quando o bloco de apoio segue intacto.
    pub fn damage_item_frame(&mut self,frame:crate::item_frame::ItemFrame,explosive:bool)->Option<crate::item_frame::ItemFrame>{
        use crate::item_frame::FrameState;
        let index=self.frame_index(frame)?;
        if frame.occupied()&&!explosive {self.item_frames[index].clear_content();}
        else if frame.ship_marker{
            self.item_frames[index].clear_content();
            self.item_frames[index].state=FrameState::Removed;
        }else{self.item_frames.remove(index);}
        Some(frame)
    }

    /// Mesmo AABB usado pelo golpe manual, sem descartar a colisão
    /// lateral da flecha. O chamador limita o segmento ao primeiro bloco.
    pub fn projectile_frame_hit(&self,origin:Vec3,dir:Vec3,reach:f32)->Option<(crate::item_frame::ItemFrame,f32)>{
        self.item_frames.iter().copied()
            .filter(|f|f.state!=crate::item_frame::FrameState::Removed)
            .filter_map(|f|crate::endgame::ray_hit_aabb(f.bounds(),origin,dir,reach).map(|d|(f,d)))
            .filter(|(f,_)|f.is_supported(self))
            .min_by(|a,b|a.1.total_cmp(&b.1))
    }

    pub fn projectile_hanging_hit(&self,origin:Vec3,dir:Vec3,reach:f32)->Option<(crate::painting::HangingTarget,f32)>{
        use crate::painting::HangingTarget;
        let frame=self.projectile_frame_hit(origin,dir,reach).map(|(f,d)|(HangingTarget::Frame(f),d));
        let max=frame.map_or(reach,|(_,d)|d);
        self.paintings.iter().enumerate().filter_map(|(i,p)|p.hit(origin,dir,max).map(|d|(i,p,d)))
            .filter(|(_,p,d)|p.supported(self)&&(frame.is_none()||*d<max))
            .min_by(|a,b|a.2.total_cmp(&b.2)).map(|(i,_,d)|(HangingTarget::Painting(i),d)).or(frame)
    }
    pub fn explode_paintings(&mut self,center:Vec3,reach:f32,covered:bool)->Vec<crate::painting::Painting>{
        if !reach.is_finite()||reach<=0.{return Vec::new();}
        let reached:Vec<_>=self.paintings.iter().filter(|p|p.supported(self)&&(p.center()-center).length()<=reach)
            .filter(|p|!covered||[-0.25,0.,0.25].into_iter().any(|y|{
                let ray=p.center()+Vec3::new(0.,y,0.)-center;
                crate::raycast::raycast_solid(self,center,ray,ray.length()).is_none()
            })).cloned().collect();
        reached.iter().filter_map(|p|self.remove_painting(p)).collect()
    }

    /// Dano direto da explosão, independente da destruição das células.
    /// Cada snapshot é removido uma vez, inclusive o marcador do navio.
    pub fn explode_item_frames(&mut self,center:Vec3,reach:f32,covered:bool)->Vec<crate::item_frame::ItemFrame>{
        if !reach.is_finite()||reach<=0. {return Vec::new();}
        let reached:Vec<_>=self.item_frames.iter().copied()
            .filter(|f|f.state!=crate::item_frame::FrameState::Removed
                && (f.center()-center).length()<=reach && f.is_supported(self))
            .filter(|f|{
                // O creeper do jogo usa três amostras de visibilidade.
                // Mantém a mesma política, mas dentro da caixa fina
                // da entidade; TNT/cristal/wither mantêm raio puro.
                if !covered{return true;}
                let (_,up)=f.plane();
                [-0.25,0.,0.25].into_iter().any(|offset|{
                    let p=f.center()+up*offset;let ray=p-center;
                    crate::raycast::raycast_solid(self,center,ray,ray.length()).is_none()
                })
            }).collect();
        reached.into_iter().filter_map(|f|self.damage_item_frame(f,true)).collect()
    }

    pub fn take_frame_elytra(&mut self, at: IVec3) -> bool {
        use crate::item_frame::FrameState;
        let Some(frame)=self.item_frames.iter().find(|f|f.at==at&&f.state==FrameState::Elytra).copied() else {return false;};
        self.attack_item_frame(frame).is_some()
    }

    /// Uma edição explícita derruba a moldura. Chunk ausente não mata
    /// a entidade; a perda de apoio é avaliada com ambos residentes.
    pub fn update_frames_at_edit(&mut self, at: IVec3) -> Vec<crate::item_frame::ItemFrame> {
        self.prune_item_frames(Some(at))
    }

    pub fn prune_item_frames(&mut self, edited:Option<IVec3>)->Vec<crate::item_frame::ItemFrame>{
        use crate::item_frame::FrameState;
        let mut lost=Vec::new();
        let mut i=0;
        while i<self.item_frames.len(){
            let f=self.item_frames[i];
            if f.state==FrameState::Removed || edited.is_some_and(|at|f.at!=at&&f.support()!=at
                &&f.at+IVec3::new(0,-1,0)!=at)
                || !self.is_resident(f.at)||!self.is_resident(f.support())||f.is_supported(self){
                i+=1;continue;
            }
            lost.push(f);
            if f.ship_marker{
                self.item_frames[i].clear_content();
                self.item_frames[i].state=FrameState::Removed;
                i+=1;
            }else{self.item_frames.remove(i);}
        }
        lost
    }

    pub fn frame_analog_facing(&self,at:IVec3,facing:u8)->Option<u8>{
        if !self.is_resident(at){return None;}
        let mut hit=None;
        for &frame in &self.item_frames {
            if frame.at!=at||frame.facing!=facing||frame.state==crate::item_frame::FrameState::Removed||!frame.is_supported(self){continue;}
            if hit.is_some(){return None;}
            hit=Some(frame.analog_signal());
        }
        hit
    }

    pub fn falling_records(&self)->&[crate::falling_blocks::FallRecord] {&self.falling_archive}

    pub fn set_falling_records(&mut self,records:&[crate::falling_blocks::FallRecord])->bool {
        use crate::falling_blocks::FallRecord;
        if !crate::falling_blocks::validate_fall_records(records)
            || records.iter().any(|r|matches!(r,FallRecord::Flying{..})
                && self.chunk(r.chunk()).is_none_or(|c|!c.edited))
        {
            return false;
        }
        self.falling_archive.clear();
        self.falling_archive.extend_from_slice(records);
        true
    }

    pub fn take_falling_records(&mut self)->Vec<crate::falling_blocks::FallRecord> {
        std::mem::take(&mut self.falling_archive)
    }

    /// Substitui o instantâneo inteiro (nunca parcialmente).
    pub fn set_drop_records(
        &mut self,
        records: &[crate::drops::DroppedItem],
        registry: &crate::item::ItemRegistry,
    ) -> Result<(), crate::drops::DropArchiveError> {
        crate::drops::validate_archive(records, registry)?;
        self.drop_archive.clear();
        self.drop_archive.extend_from_slice(records);
        Ok(())
    }

    #[cfg(feature="qa-feather-runtime-room")]
    pub(crate) fn feather_room_drop_rows_mut(&mut self)->&mut [crate::drops::DroppedItem]{&mut self.drop_archive}
    #[cfg(feature="qa-skeleton-trap-items")]
    pub(crate) fn skeleton_item_drop_rows_mut(&mut self)->&mut [crate::drops::DroppedItem]{&mut self.drop_archive}
    pub fn drop_records(&self) -> &[crate::drops::DroppedItem] {
        &self.drop_archive
    }

    /// Transferência do save ao jogo vivo; chamar só uma vez no load.
    pub fn take_drop_records(&mut self) -> Vec<crate::drops::DroppedItem> {
        std::mem::take(&mut self.drop_archive)
    }

    /// Substitui o instantâneo dos orbes somente após toda a validação.
    pub fn set_orb_records(
        &mut self,
        records: &[crate::drops::XpOrb],
    ) -> Result<(), crate::drops::DropArchiveError> {
        crate::drops::validate_orb_archive(records)?;
        self.orb_archive.clear();
        self.orb_archive.extend_from_slice(records);
        Ok(())
    }

    pub fn orb_records(&self) -> &[crate::drops::XpOrb] {
        &self.orb_archive
    }

    /// Transferência dos orbes reconstruídos para a simulação viva.
    pub fn take_orb_records(&mut self) -> Vec<crate::drops::XpOrb> {
        std::mem::take(&mut self.orb_archive)
    }

    pub fn set_boat_records(
        &mut self, records: &[crate::boat::BoatRecord],
    ) -> Result<(), crate::boat::BoatArchiveError> {
        crate::boat::validate_records(records)?;
        self.boat_archive.clear();
        self.boat_archive.extend_from_slice(records);
        Ok(())
    }

    pub fn boat_records(&self) -> &[crate::boat::BoatRecord] {
        &self.boat_archive
    }

    pub fn take_boat_records(&mut self) -> Vec<crate::boat::BoatRecord> {
        std::mem::take(&mut self.boat_archive)
    }

    pub fn set_horse_records(&mut self, rows: &[crate::horse::HorseRecord]) -> bool {
        if !crate::horse::validate_records(rows) { return false; }
        #[cfg(feature="qa-equine-cargo-profile")] if !self.equine_archive.is_empty()&&!crate::equine_cargo::valid_archive(&self.equine_archive,rows,self.horse_life_archive.as_ref(),&crate::item::ItemRegistry::new()){return false;}
        #[cfg(feature="qa-skeleton-trap-profile")] if !self.skeleton_trap_archive.valid(rows,&self.equine_archive){return false;}
        self.horse_archive.clear();
        self.horse_archive.extend_from_slice(rows);
        true
    }

    pub fn horse_records(&self) -> &[crate::horse::HorseRecord] { &self.horse_archive }
    #[cfg(feature="qa-horse-life-native")]
    pub(crate) fn horse_life_archive(&self)->Option<&crate::horse_breeding::Archive>{self.horse_life_archive.as_ref()}
    #[cfg(feature="qa-horse-life-native")]
    pub(crate) fn set_horse_life_archive(&mut self,s:Option<crate::horse_breeding::Archive>)->bool{
        if s.as_ref().is_some_and(|s|!s.valid(&self.horse_archive)){return false;}
        #[cfg(feature="qa-equine-cargo-profile")] if !self.equine_archive.is_empty()&&!crate::equine_cargo::valid_archive(&self.equine_archive,&self.horse_archive,s.as_ref(),&crate::item::ItemRegistry::new()){return false;}
        self.horse_life_archive=s;true
    }
    #[cfg(feature="qa-horse-life-native")]
    pub(crate) fn take_horse_life_archive(&mut self)->Option<crate::horse_breeding::Archive>{self.horse_life_archive.take()}


    #[cfg(feature="qa-equine-cargo-profile")]
    pub(crate) fn equine_archive(&self)->&[crate::equine_cargo::Record]{&self.equine_archive}
    #[cfg(feature="qa-equine-cargo-profile")]
    pub(crate) fn set_equine_archive(&mut self,rows:&[crate::equine_cargo::Record],reg:&crate::item::ItemRegistry)->bool{
        if !crate::equine_cargo::valid_archive(rows,&self.horse_archive,self.horse_life_archive.as_ref(),reg){return false}
        #[cfg(feature="qa-skeleton-trap-profile")] if !self.skeleton_trap_archive.valid(&self.horse_archive,rows){return false;}
        self.equine_archive=rows.to_vec();true
    }
    /// One actual vehicle snapshot, committed only after all three carriers
    /// agree. Replacing a post-death body cannot strand yesterday's cargo.
    #[cfg(feature="qa-equine-cargo-profile")]
    pub(crate) fn replace_equine_fleet_archives(&mut self,bodies:&[crate::horse::HorseRecord],life:Option<crate::horse_breeding::Archive>,rows:&[crate::equine_cargo::Record],reg:&crate::item::ItemRegistry)->bool{
        if !crate::horse::validate_records(bodies)||life.as_ref().is_some_and(|s|!s.valid(bodies))
            ||!crate::equine_cargo::valid_archive(rows,bodies,life.as_ref(),reg){return false}
        #[cfg(feature="qa-skeleton-trap-profile")] if !self.skeleton_trap_archive.valid(bodies,rows){return false;}
        self.horse_archive=bodies.to_vec();self.horse_life_archive=life;self.equine_archive=rows.to_vec();true
    }
    #[cfg(feature="qa-equine-cargo-profile")]
    pub(crate) fn take_equine_archive(&mut self)->Vec<crate::equine_cargo::Record>{std::mem::take(&mut self.equine_archive)}

    #[cfg(feature="qa-skeleton-trap-profile")]
    pub(crate) fn skeleton_trap_archive(&self)->&crate::horse::TrapArchive{&self.skeleton_trap_archive}
    #[cfg(feature="qa-skeleton-trap-profile")]
    pub(crate) fn set_skeleton_trap_archive(&mut self,archive:crate::horse::TrapArchive)->bool{
        if !archive.valid(&self.horse_archive,&self.equine_archive){return false}
        #[cfg(feature="qa-skeleton-trap-gear-profile")] if !crate::horse::skeleton_equipment::gear_bound_to_riders(&archive,&self.skeleton_gear_archive){return false;}
        self.skeleton_trap_archive=archive;true
    }
    #[cfg(feature="qa-skeleton-trap-profile")]
    pub(crate) fn replace_skeleton_trap_archives(&mut self,bodies:&[crate::horse::HorseRecord],life:Option<crate::horse_breeding::Archive>,equines:&[crate::equine_cargo::Record],archive:crate::horse::TrapArchive,reg:&crate::item::ItemRegistry)->bool{
        if !crate::horse::validate_records(bodies)||life.as_ref().is_some_and(|a|!a.valid(bodies))
            ||!crate::equine_cargo::valid_archive(equines,bodies,life.as_ref(),reg)||!archive.valid(bodies,equines){return false}
        #[cfg(feature="qa-skeleton-trap-gear-profile")] if !crate::horse::skeleton_equipment::gear_bound_to_riders(&archive,&self.skeleton_gear_archive){return false;}
        self.horse_archive=bodies.to_vec();self.horse_life_archive=life;self.equine_archive=equines.to_vec();self.skeleton_trap_archive=archive;true
    }
    #[cfg(feature="qa-skeleton-trap-gear-profile")]
    pub(crate) fn skeleton_gear_archive(&self)->&[crate::horse::skeleton_equipment::GearRecord]{&self.skeleton_gear_archive}
    #[cfg(feature="qa-skeleton-trap-gear-profile")]
    pub(crate) fn set_skeleton_gear_archive(&mut self,rows:&[crate::horse::skeleton_equipment::GearRecord])->bool{
        if (!self.skeleton_gear_archive.is_empty()&&self.skeleton_gear_archive!=rows)||!crate::horse::skeleton_equipment::gear_bound_to_riders(&self.skeleton_trap_archive,rows){return false}
        self.skeleton_gear_archive=rows.to_vec();true
    }
    #[cfg(feature="qa-skeleton-trap-gear-profile")]
    pub(crate) fn replace_skeleton_trap_and_gear_archives(&mut self,bodies:&[crate::horse::HorseRecord],life:Option<crate::horse_breeding::Archive>,equines:&[crate::equine_cargo::Record],archive:crate::horse::TrapArchive,gear:&[crate::horse::skeleton_equipment::GearRecord],reg:&crate::item::ItemRegistry)->bool{
        if !crate::horse::validate_records(bodies)||life.as_ref().is_some_and(|a|!a.valid(bodies))
            ||!crate::equine_cargo::valid_archive(equines,bodies,life.as_ref(),reg)||!archive.valid(bodies,equines)
            ||!crate::horse::skeleton_equipment::gear_bound_to_riders(&archive,gear){return false}
        self.horse_archive=bodies.to_vec();self.horse_life_archive=life;self.equine_archive=equines.to_vec();self.skeleton_trap_archive=archive;self.skeleton_gear_archive=gear.to_vec();true
    }
    #[cfg(feature="qa-skeleton-trap-gear-profile")]
    pub(crate) fn take_skeleton_gear_archive(&mut self)->Vec<crate::horse::skeleton_equipment::GearRecord>{std::mem::take(&mut self.skeleton_gear_archive)}
    #[cfg(feature="qa-skeleton-trap-profile")]
    pub(crate) fn take_skeleton_trap_archive(&mut self)->crate::horse::TrapArchive{std::mem::take(&mut self.skeleton_trap_archive)}
    pub fn take_horse_records(&mut self) -> Vec<crate::horse::HorseRecord> {
        std::mem::take(&mut self.horse_archive)
    }

    pub fn set_cart_records(&mut self, rows: &[crate::minecart::CartRecord]) -> bool {
        if !crate::minecart::validate_records(rows) { return false; }
        self.cart_archive.clear();
        self.cart_archive.extend_from_slice(rows);
        true
    }

    pub fn cart_records(&self) -> &[crate::minecart::CartRecord] {
        &self.cart_archive
    }

    pub fn take_cart_records(&mut self) -> Vec<crate::minecart::CartRecord> {
        std::mem::take(&mut self.cart_archive)
    }

    pub fn set_squid_records(&mut self,rows:&[crate::squid::SquidRecord])->bool{
        if !crate::squid::validate(rows){return false;}
        self.squid_archive=rows.to_vec();true
    }
    pub fn squid_records(&self)->&[crate::squid::SquidRecord]{&self.squid_archive}
    pub fn take_squid_records(&mut self)->Vec<crate::squid::SquidRecord>{std::mem::take(&mut self.squid_archive)}

    pub fn set_cod_records(&mut self, rows:&[crate::cod::CodRecord])->bool {
        if !crate::cod::validate_records(rows) {return false;}
        self.cod_archive.clear();
        self.cod_archive.extend_from_slice(rows);
        true
    }
    pub fn cod_records(&self)->&[crate::cod::CodRecord] {&self.cod_archive}
    pub fn take_cod_records(&mut self)->Vec<crate::cod::CodRecord> {std::mem::take(&mut self.cod_archive)}

    pub fn set_campfire_records(
        &mut self, rows:&[crate::campfire::CampfireRecord], registry:&crate::item::ItemRegistry,
    )->bool{
        if !crate::campfire::validate_records(rows,registry){return false;}
        self.campfire_archive.clear();
        self.campfire_archive.extend_from_slice(rows);
        true
    }

    pub fn campfire_records(&self)->&[crate::campfire::CampfireRecord]{
        &self.campfire_archive
    }

    pub fn take_campfire_records(&mut self)->Vec<crate::campfire::CampfireRecord>{
        std::mem::take(&mut self.campfire_archive)
    }

    pub fn set_armadillo_records(&mut self,records:&[crate::armadillo::ArmadilloRecord])->bool{
        if !crate::armadillo::valid(records){return false;}
        self.armadillo_archive=records.to_vec();true
    }
    pub fn armadillo_records(&self)->&[crate::armadillo::ArmadilloRecord]{&self.armadillo_archive}
    pub fn take_armadillo_records(&mut self)->Vec<crate::armadillo::ArmadilloRecord>{std::mem::take(&mut self.armadillo_archive)}
    #[cfg(feature="qa-armadillo-scute-archive")]
    pub(crate) fn armadillo_scute_records(&self)->&[crate::armadillo_scute::Record]{&self.armadillo_scute_archive}
    #[cfg(feature="qa-armadillo-scute-archive")]
    pub(crate) fn set_armadillo_scute_records(&mut self,rows:&[crate::armadillo_scute::Record])->bool{
        if !rows.is_empty()&&(self.dimension!=Dimension::Overworld||
            rows.iter().any(|r|!self.armadillo_archive.iter().any(|a|a.id==r.id))){return false;}
        let Some(bytes)=crate::armadillo_scute::encode(rows)else{return false;};
        let Some(sorted)=crate::armadillo_scute::decode(&bytes)else{return false;};
        self.armadillo_scute_archive=sorted;true
    }
    #[cfg(feature="qa-armadillo-scute-archive")]
    pub(crate) fn take_armadillo_scute_records(&mut self)->Vec<crate::armadillo_scute::Record>{std::mem::take(&mut self.armadillo_scute_archive)}

    /// For a disposable prepared QA world; normal generation never calls this.
    pub fn set_qa_witches(&mut self,mobs:&[crate::mobs::Mob])->bool{
        if mobs.iter().any(|m|m.kind!=crate::mobs::MobKind::Witch||m.health<=0.){return false;}
        self.set_witch_records(&crate::witch::snapshot(mobs))
    }
    pub fn qa_witch_count(&self)->usize{self.witch_archive.len()}
    pub fn set_qa_slimes(&mut self,mobs:&[crate::mobs::Mob])->bool{
        if mobs.iter().any(|m|!m.kind.is_slime()||m.health<=0.){return false;}
        self.set_slime_records(&crate::slime::snapshot(mobs))
    }
    pub fn qa_slime_count(&self)->usize{self.slime_archive.len()}
    pub(crate) fn slime_records(&self)->&[crate::slime::Record]{&self.slime_archive}
    pub(crate) fn set_slime_records(&mut self,rs:&[crate::slime::Record])->bool{
        if !crate::slime::valid(rs){return false;}self.slime_archive=rs.to_vec();true
    }
    pub(crate) fn take_slime_records(&mut self)->Vec<crate::slime::Record>{std::mem::take(&mut self.slime_archive)}
    pub fn set_qa_husks(&mut self,mobs:&[crate::mobs::Mob])->bool{
        if mobs.iter().any(|m|m.kind!=crate::mobs::MobKind::Husk||m.health<=0.){return false;}
        self.set_husk_records(&crate::husk::snapshot(mobs))
    }
    pub fn qa_husk_count(&self)->usize{self.husk_archive.len()}
    pub(crate) fn husk_records(&self)->&[crate::husk::Record]{&self.husk_archive}
    pub(crate) fn set_husk_records(&mut self,rs:&[crate::husk::Record])->bool{
        if !crate::husk::valid(rs){return false;}self.husk_archive=rs.to_vec();true
    }
    pub(crate) fn take_husk_records(&mut self)->Vec<crate::husk::Record>{std::mem::take(&mut self.husk_archive)}
    pub fn set_qa_cave_spiders(&mut self,mobs:&[crate::mobs::Mob])->bool{
        if mobs.iter().any(|m|m.kind!=crate::mobs::MobKind::CaveSpider||m.health<=0.){return false;}
        self.set_cave_spider_records(&crate::cave_spider::snapshot(mobs))
    }
    pub fn qa_cave_spider_count(&self)->usize{self.cave_spider_archive.len()}
    pub(crate) fn cave_spider_records(&self)->&[crate::cave_spider::Record]{&self.cave_spider_archive}
    pub(crate) fn set_cave_spider_records(&mut self,rs:&[crate::cave_spider::Record])->bool{
        if !crate::cave_spider::valid(rs){return false;}self.cave_spider_archive=rs.to_vec();true
    }
    pub(crate) fn take_cave_spider_records(&mut self)->Vec<crate::cave_spider::Record>{std::mem::take(&mut self.cave_spider_archive)}
    pub fn set_qa_strays(&mut self,mobs:&[crate::mobs::Mob])->bool{
        if mobs.iter().any(|m|m.kind!=crate::mobs::MobKind::Stray||m.health<=0.){return false;}
        self.set_stray_records(&crate::tipped_arrow::snapshot_strays(mobs))
    }
    pub fn qa_stray_count(&self)->usize{self.stray_archive.len()}
    pub(crate) fn stray_records(&self)->&[crate::tipped_arrow::StrayRecord]{&self.stray_archive}
    pub(crate) fn set_stray_records(&mut self,rs:&[crate::tipped_arrow::StrayRecord])->bool{
        if !crate::tipped_arrow::valid_strays(rs){return false;}self.stray_archive=rs.to_vec();true
    }
    pub(crate) fn take_stray_records(&mut self)->Vec<crate::tipped_arrow::StrayRecord>{std::mem::take(&mut self.stray_archive)}
    pub(crate) fn witch_records(&self)->&[crate::witch::Record]{&self.witch_archive}
    pub(crate) fn set_witch_records(&mut self,rs:&[crate::witch::Record])->bool{
        if !crate::witch::valid(rs){return false;}self.witch_archive=rs.to_vec();true
    }
    pub(crate) fn take_witch_records(&mut self)->Vec<crate::witch::Record>{std::mem::take(&mut self.witch_archive)}
    #[cfg(feature="qa-hut-cat-native")]
    pub(crate) fn hut_cat_records(&self)->&[crate::hut_cat_native::Record]{&self.hut_cat_archive}
    #[cfg(feature="qa-hut-cat-native")]
    pub(crate) fn set_hut_cat_records(&mut self,rows:&[crate::hut_cat_native::Record])->bool{
        if !crate::hut_cat_native::valid(rows){return false;}
        self.hut_cat_archive=rows.to_vec();self.hut_cat_archive.sort_unstable_by_key(|r|r.id);true
    }
    #[cfg(feature="qa-hut-cat-native")]
    pub(crate) fn take_hut_cat_records(&mut self)->Vec<crate::hut_cat_native::Record>{std::mem::take(&mut self.hut_cat_archive)}

    #[cfg(feature="qa-ocelot-profile")]
    pub(crate) fn ocelot_records(&self)->&[crate::ocelot_record::Record]{&self.ocelot_records}
    #[cfg(feature="qa-ocelot-profile")]
    pub(crate) fn set_ocelot_records(&mut self,rows:&[crate::ocelot_record::Record])->bool{
        if !crate::ocelot_record::valid(self.dimension,rows){return false;}
        self.ocelot_records=rows.to_vec();self.ocelot_records.sort_unstable_by_key(|r|r.body.id);true
    }
    #[cfg(feature="qa-ocelot-profile")]
    pub(crate) fn take_ocelot_records(&mut self)->Vec<crate::ocelot_record::Record>{std::mem::take(&mut self.ocelot_records)}
    #[cfg(feature="qa-ocelot-breed-profile")]
    pub(crate) fn ocelot_lifecycles(&self)->&[crate::ocelot_lifecycle::Record]{&self.ocelot_lifecycles}
    #[cfg(feature="qa-ocelot-breed-profile")]
    pub(crate) fn set_ocelot_lifecycles(&mut self,rows:&[crate::ocelot_lifecycle::Record])->bool{
        if !crate::ocelot_lifecycle::valid(rows)||rows.iter().any(|r|!self.ocelot_records.iter().any(|b|b.body.id==r.id)){return false;}
        self.ocelot_lifecycles=rows.to_vec();self.ocelot_lifecycles.sort_unstable_by_key(|r|r.id);true
    }
    #[cfg(feature="qa-ocelot-breed-profile")]
    pub(crate) fn take_ocelot_lifecycles(&mut self)->Vec<crate::ocelot_lifecycle::Record>{std::mem::take(&mut self.ocelot_lifecycles)}
    #[cfg(feature="qa-parrot-archive")]
    pub(crate) fn parrot_records(&self)->&[crate::parrot_archive::Record]{&self.parrot_archive}
    #[cfg(feature="qa-parrot-archive")]
    pub(crate) fn set_parrot_records(&mut self,rows:&[crate::parrot_archive::Record])->bool{
        if !crate::parrot_archive::valid(self.dimension,rows){return false;}
        self.parrot_archive=rows.to_vec();self.parrot_archive.sort_unstable_by_key(|r|r.body.id);true
    }
    #[cfg(feature="qa-parrot-archive")]
    pub(crate) fn take_parrot_records(&mut self)->Vec<crate::parrot_archive::Record>{std::mem::take(&mut self.parrot_archive)}
    #[cfg(feature="qa-endermite-ordinary")]
    pub(crate) fn ordinary_endermite_records(&self)->&[crate::endermite_ordinary::Record]{&self.ordinary_endermite_archive}
    #[cfg(feature="qa-endermite-ordinary")]
    pub(crate) fn set_ordinary_endermite_records(&mut self,rows:&[crate::endermite_ordinary::Record])->bool{
        if !crate::endermite_ordinary::valid(self.dimension,rows){return false;}
        self.ordinary_endermite_archive=rows.to_vec();self.ordinary_endermite_archive.sort_unstable_by_key(|r|r.body.id);true
    }
    #[cfg(feature="qa-endermite-ordinary")]
    pub(crate) fn take_ordinary_endermite_records(&mut self)->Vec<crate::endermite_ordinary::Record>{std::mem::take(&mut self.ordinary_endermite_archive)}
    #[cfg(feature="qa-pearl-ordinary-archive")]
    pub(crate) fn native_pearl_archive(&self)->Option<&crate::pearl_ordinary_core::Snapshot>{self.native_pearl_archive.as_ref()}
    #[cfg(feature="qa-pearl-ordinary-archive")]
    pub(crate) fn set_native_pearl_archive(&mut self,value:Option<crate::pearl_ordinary_core::Snapshot>)->bool{
        if value.as_ref().is_some_and(|s|!s.valid(self.dimension)){return false;}
        self.native_pearl_archive=value;true
    }
    #[cfg(feature="qa-pearl-ordinary-archive")]
    pub(crate) fn take_native_pearl_archive(&mut self)->Option<crate::pearl_ordinary_core::Snapshot>{self.native_pearl_archive.take()}
    pub fn set_wolf_records(&mut self,records:&[crate::wolf::WolfRecord])->bool{
        if !crate::wolf::valid(records){return false;}
        self.wolf_archive=records.to_vec();true
    }
    pub fn wolf_records(&self)->&[crate::wolf::WolfRecord]{&self.wolf_archive}
    pub fn take_wolf_records(&mut self)->Vec<crate::wolf::WolfRecord>{std::mem::take(&mut self.wolf_archive)}

    pub fn set_farm_records(&mut self, records: &[crate::farm_save::FarmRecord])
        -> Result<(), crate::farm_save::FarmCodecError> {
        self.farm_archive = crate::farm_save::encode(records)?;
        Ok(())
    }

    pub fn farm_records(&self) -> Vec<crate::farm_save::FarmRecord> {
        if self.farm_archive.is_empty() { return Vec::new(); }
        crate::farm_save::decode(&self.farm_archive)
            .expect("arquivo de curral previamente validado").0
    }

    pub fn pig_saddle_ids(&self)->&[u64]{&self.pig_saddle_ids}
    pub fn set_pig_saddle_ids(&mut self,ids:&[u64])->bool{
        if ids.len()>crate::farm_save::CAP{return false;}
        let mut ids=ids.to_vec();ids.sort_unstable();
        if ids.windows(2).any(|p|p[0]==p[1]){return false;}
        let farm=self.farm_records();
        if ids.iter().any(|&id|!farm.binary_search_by_key(&id,|r|r.id).ok().is_some_and(|index|matches!(farm[index].kind,crate::mobs::MobKind::Pig|crate::mobs::MobKind::Camel)&&farm[index].juvenile_ticks==0)){return false;}
        self.pig_saddle_ids=ids;true
    }
    pub(crate) fn farm_archive(&self) -> &[u8] {
        &self.farm_archive
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }

    /// Progresso volátil de reabertura; não invalida luz, geometria
    /// ou o estado editado do chunk.
    pub(crate) fn advance_reopened_flow(&mut self, pos: ChunkPos, cursor: Option<u16>) -> bool {
        let Some(c) = self.chunks.get_mut(&pos) else { return false; };
        if let Some(cursor) = cursor {
            c.reopened_flow_cursor = cursor;
        } else {
            c.reopened_flow_mask &= c.reopened_flow_mask.wrapping_sub(1);
            c.reopened_flow_cursor = 0;
        }
        c.reopened_flow_mask != 0
    }

    pub(crate) fn restore_aquifer_column(&mut self, pos: ChunkPos, column: u8, mask: u128) -> bool {
        self.chunks.get_mut(&pos).is_some_and(|chunk| chunk.edited && chunk.restore_aquifer_column(column, mask))
    }

    pub(crate) fn restore_river_surface(&mut self, pos: ChunkPos, column: u8, code: u16) -> bool {
        let x = i32::from(column % 16);
        let z = i32::from(column / 16);
        let y = i32::from(code >> 4);
        let direction = (code & 15) as u8;
        let Some(chunk) = self.chunks.get_mut(&pos) else { return false };
        if y <= crate::geography::SEA_LEVEL
            || !(1..=8).contains(&direction)
            || !crate::block::is_water(chunk.get(x,y,z))
            || chunk.river_surface_current(x,y,z) != 0 {
            return false;
        }
        chunk.mark_river_surface(x,y,z,direction);
        true
    }

    /// O chunk desta posição está residente? `get_block` devolve AIR
    /// para chunk ausente — quem não pode confundir ausência com ar
    /// (fluido na fronteira, malha da borda) pergunta aqui antes.
    pub fn is_resident(&self, p: IVec3) -> bool {
        (0..WORLD_HEIGHT).contains(&p.y)
            && self.chunks.contains_key(&ChunkPos::from_world(p.x, p.z))
    }

    #[cfg(feature="qa-composter-common-native")]
    pub(crate) fn composter_level_changed(&mut self,p:IVec3)->bool{
        if self.get_block(p)!=crate::block::COMPOSTER{return false;}
        let Some(chunk)=self.chunks.get_mut(&ChunkPos::from_world(p.x,p.z))else{return false;};
        chunk.edited=true;chunk.dirty=true;
        self.observer_sensor_edit(p);self.registrar(MudancaMundo::Edicao(p));true
    }
    pub fn chunks(&self) -> impl Iterator<Item = &Chunk> {
        self.chunks.values()
    }

    /// Constrói apenas o estado de blocos para a bancada de nascentes.
    /// Nunca salvar, renderizar ou inserir seus chunks num mundo vivo
    /// sem reconstruir a iluminação. A fila de fluido só lê blocos.
    #[cfg(feature = "qa-spring-probe")]
    #[doc(hidden)]
    pub fn spring_probe_from_chunks(seed: u64, chunks: Vec<Chunk>) -> Self {
        let mut world = Self::new(seed);
        world.chunks.extend(chunks.into_iter().map(|c| (c.pos, c)));
        world
    }

    /// Insere a preparação explícita de bétulas/ninhos do Muse.
    /// Sem substituição de residente; a colônia e o chunk são admitidos
    /// juntos ou recusados. Um ninho de save não possui esta proveniência.
    #[cfg(any(test, feature = "qa-natural-bees"))]
    pub fn insert_natural_bees_qa(&mut self, prepared: crate::generation::NaturalBeesQaChunk) -> bool {
        let crate::generation::NaturalBeesQaChunk {seed, mut chunk, nests} = prepared;
        if self.dimension != crate::dimension::Dimension::Overworld || self.seed != seed
            || self.chunks.contains_key(&chunk.pos) || chunk.edited
        { return false; }
        // Reject any unmarked nest/hive, including a future structure
        // generating a hive after the tree pass. A raw ID is not evidence.
        if chunk.blocks().iter().filter(|&&id| crate::bee::HivePose::from_id(id).is_some()).count() != nests.len() {
            return false;
        }
        let mut staged = self.bees.clone();
        for (at,id) in &nests {
            if ChunkPos::from_world(at.x,at.z) != chunk.pos
                || !crate::bee::HivePose::from_id(*id).is_some_and(|h| h.nest && !h.full)
                || chunk.get(at.x.rem_euclid(16),at.y,at.z.rem_euclid(16)) != *id
                || !staged.place(*at)
            { return false; }
            for _ in 0..crate::bee::CAPACITY {
                if !staged.add_inside_qa(*at) { return false; }
            }
        }
        // Preserva também bétulas QA sem ninho (gerador normal não as recria).
        chunk.edited = true;
        self.insert_chunk(chunk);
        self.bees = staged;
        true
    }

    pub fn insert_chunk(&mut self, chunk: Chunk) {
        let pos = chunk.pos;
        self.replace_observer_chunk(&chunk);
        self.chunks.insert(pos, chunk);
        // A luz atravessa a borda: o chunk novo e os vizinhos recalculam.
        self.relight_area(pos);
        self.reconcile_arrival_block_light(&[pos,pos.offset(1,0),pos.offset(-1,0),pos.offset(0,1),pos.offset(0,-1)]);
        self.register_end_city_arrival(pos);
    }

    /// Insere vários chunks de uma vez com um único relight da união das
    /// áreas. Inserir um a um relightava os mesmos vizinhos repetidos
    /// (4 chunks vizinhos = 20 relights de chunk; em lote, ~8).
    pub fn insert_chunks_batch(&mut self, chunks: Vec<Chunk>) {
        let mut positions: Vec<ChunkPos> = Vec::new();
        for chunk in chunks {
            let pos = chunk.pos;
            self.replace_observer_chunk(&chunk);
            self.chunks.insert(pos, chunk);
            for p in [
                pos,
                pos.offset(1, 0),
                pos.offset(-1, 0),
                pos.offset(0, 1),
                pos.offset(0, -1),
            ] {
                if !positions.contains(&p) {
                    positions.push(p);
                }
            }
        }
        self.relight_positions(&positions);
        self.reconcile_arrival_block_light(&positions);
        if self.end_city_plan.is_some() {
            for pos in positions { self.register_end_city_arrival(pos); }
        }
    }

    /// The two-pass cross relight can leave transient emissive residuals
    /// when a light path crosses two perpendicular chunk edges. Inspect
    /// only shared block-light boundaries; don't re-run sky or all nearby
    /// meshes. A zero-light pair is a constant-time rejection per cell.
    fn reconcile_arrival_block_light(&mut self,positions:&[ChunkPos]){
        use std::collections::BTreeSet;
        let mut pairs=BTreeSet::new();
        for &p in positions {if !self.chunks.contains_key(&p){continue;}
            for (dx,dz) in LIGHT_SIDES {let q=p.offset(dx,dz);if self.chunks.contains_key(&q){
                pairs.insert(if p<q{(p,q)}else{(q,p)});
            }}
        }
        let mut pending=BTreeSet::new();
        let table=crate::chunk::class_table();
        let needs=|w:&World,c:&Chunk,x:i32,y:i32,z:i32,level:u8|->bool{
            let class=crate::chunk::classify(table,c.get(x,y,z));
            let expected=if class.opaque{class.emission}else{
                // Four or five of the six neighbor reads usually stay
                // in the same chunk. Avoid hash lookup for those reads.
                let (ox,oz)=c.pos.origin();
                let mut incoming=0u8;
                for (dx,dy,dz) in [(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)]{
                    let(nx,ny,nz)=(x+dx,y+dy,z+dz);
                    let b=if Chunk::in_bounds(nx,ny,nz){
                        c.block_light()[Chunk::cell_index(nx,ny,nz)]
                    }else{w.get_light(IVec3::new(ox+nx,ny,oz+nz)).1};
                    incoming=incoming.max(b);
                }
                class.emission.max(incoming.saturating_sub(class.light_attenuation.max(1)))
            };
            level!=expected
        };
        for (a,b) in pairs{
            let ca=&self.chunks[&a];let cb=&self.chunks[&b];
            let dx=b.x-a.x;let dz=b.z-a.z;
            let mut sides=[false;2];
            for y in 0..WORLD_HEIGHT{for t in 0..CHUNK_SIZE{
                let (ax,az,bx,bz)=if dx==1{(15,t,0,t)}else if dx== -1{(0,t,15,t)}
                    else if dz==1{(t,15,t,0)}else{(t,0,t,15)};
                let la=ca.block_light()[Chunk::cell_index(ax,y,az)];
                let lb=cb.block_light()[Chunk::cell_index(bx,y,bz)];
                if la==0&&lb==0{continue;}
                if !sides[0]&&needs(self,ca,ax,y,az,la){sides[0]=true;}
                if !sides[1]&&needs(self,cb,bx,y,bz,lb){sides[1]=true;}
                if sides[0]&&sides[1]{break;}
            }if sides[0]&&sides[1]{break;}}
            if sides[0]{pending.insert(a);}
            if sides[1]{pending.insert(b);}
        }
        // Block light attenuates by at least one at every step. Solving
        // residuals from current adjacent faces converges without a
        // perpetual self-supporting light cycle, including decreases.
        while let Some(p)=pending.pop_first(){
            let Some(c)=self.chunks.get(&p)else{continue;};
            let next=light::draft_block_light(c,self.relight_border(p,None,None,self.dimension.ambient_sky_light()));
            if c.block_light()==next.as_slice(){continue;}
            let mut changed_faces=[false;4];
            for (side,_) in LIGHT_SIDES.into_iter().enumerate(){
                let (start,stride)=match side{0=>(15,16),1=>(0,16),2=>(240,1),_=>(0,1)};
                changed_faces[side]=(0..WORLD_HEIGHT as usize).any(|y|(0..16).any(|t|{
                    let i=y*256+start+t*stride;c.block_light()[i]!=next[i]
                }));
            }
            self.chunks.get_mut(&p).unwrap().block_light_mut().copy_from_slice(&next);
            self.bump_external_light_revision(p);
            self.arrival_light_remesh.insert(p);
            for (side,(dx,dz)) in LIGHT_SIDES.into_iter().enumerate(){
                let q=p.offset(dx,dz);
                if changed_faces[side]&&self.chunks.contains_key(&q){pending.insert(q);}
            }
        }
    }

    pub(crate) fn take_arrival_light_remesh(&mut self)->std::collections::BTreeSet<ChunkPos>{
        std::mem::take(&mut self.arrival_light_remesh)
    }
    /// Recalcula a luz de um chunk (se existir), semeando das bordas dos
    /// vizinhos já carregados. Vizinho ausente não semeia nada.
    pub fn relight_chunk(&mut self, pos: ChunkPos) {
        if self.chunks.contains_key(&pos) {
            #[cfg(feature="qa-light-boundary-closure")]
            let before=self.repair_capture_outer(&[pos]);
            self.bump_external_light_revision(pos);
            self.relight_chunk_inner(pos, None, None);
            #[cfg(feature="qa-light-boundary-closure")]
            { self.mark_light_repair(&[pos]); self.mark_light_repair_touched(&[pos]);self.repair_mark_outer(before); }
        }
    }

    pub(crate) fn external_light_revision(&self, pos: ChunkPos) -> Option<u64> {
        self.chunks.contains_key(&pos).then(|| {
            self.external_light_revisions.get(&pos).copied().unwrap_or(0)
        })
    }

    pub(crate) fn bump_external_light_revision(&mut self, pos: ChunkPos) {
        self.next_light_revision += 1;
        self.external_light_revisions.insert(pos, self.next_light_revision);
    }

    /// Fase 1 do relight orçado de um grupo (fluido): recalcula o chunk
    /// semeando só de fora do grupo e devolve o resultado em rascunho,
    /// **sem tocar a luz visível** — a fase 1 é mais escura por
    /// construção (vizinho do grupo não semeia), e expô-la por vários
    /// frames escureceria a tela enquanto o orçamento drena. Quem
    /// chama guarda o rascunho e aplica na fase 2.
    pub fn relight_chunk_phase1(
        &self,
        pos: ChunkPos,
        group: &HashSet<ChunkPos>,
    ) -> Option<(Vec<u8>, Vec<u8>)> {
        let chunk = self.chunks.get(&pos)?;
        let ambient = self.dimension.ambient_sky_light();
        Some(light::draft_chunk_light(
            chunk, self.relight_border(pos, Some(group), None, ambient), ambient,
        ))
    }

    /// Fase 2 do relight orçado: recalcula o chunk semeando das bordas
    /// com os rascunhos da fase 1 dos vizinhos do grupo (e da luz atual
    /// fora dele) e grava o resultado final na luz visível. Semear da
    /// fase 1 basta: luz legítima de dentro do grupo já está no
    /// rascunho do vizinho, e luz fantasma foi apagada lá.
    pub fn relight_chunk_phase2(
        &mut self,
        pos: ChunkPos,
        phase1: &HashMap<ChunkPos, (Vec<u8>, Vec<u8>)>,
    ) {
        self.relight_chunk_inner(pos, None, Some(FirstPass::Complete(phase1)));
    }

    /// Mesma fase 2 com comparação exata antes de publicar. Reusa
    /// os canais descartados pelo chunk, ou o rascunho se nada mudou.
    pub(crate) fn relight_chunk_phase2_compare(
        &mut self,
        pos: ChunkPos,
        phase1: &HashMap<ChunkPos, (Vec<u8>, Vec<u8>)>,
        draft: &mut (Vec<u8>, Vec<u8>),
    ) -> bool {
        let Some(chunk) = self.chunks.get(&pos) else { return true; };
        let ambient = self.dimension.ambient_sky_light();
        light::recompute_draft(chunk, draft, self.relight_border(pos, None, Some(FirstPass::Complete(phase1)), ambient), ambient);
        if chunk.sky_light() == draft.0 && chunk.block_light() == draft.1 {
            return false;
        }
        self.chunks.get_mut(&pos).expect("chunk residente").exchange_light(draft);
        true
    }

    #[cfg(feature="qa-light-boundary-closure")]
    fn repair_capture_outer(&self,set:&[ChunkPos])->Vec<(ChunkPos,LightBorders)> {
        if !crate::fluid::boundary_closure_enabled(){return Vec::new();}
        let group:HashSet<_>=set.iter().copied().collect();
        let external:HashSet<_>=set.iter().flat_map(|&p|LIGHT_SIDES.map(|(dx,dz)|p.offset(dx,dz)))
            .filter(|p|!group.contains(p)&&self.chunks.contains_key(p)).collect();
        set.iter().filter_map(|&p|self.chunks.get(&p).map(|c|(p,light_faces(c,&external)))).collect()
    }

    #[cfg(feature="qa-light-boundary-closure")]
    fn repair_mark_outer(&mut self,before:Vec<(ChunkPos,LightBorders)>) {
        for (p,faces) in before{
            let Some(c)=self.chunks.get(&p) else{continue};
            let neighbors:HashSet<_>=LIGHT_SIDES.into_iter().enumerate().filter_map(|(i,(dx,dz))|
                (!faces[i].is_empty()).then(||p.offset(-dx,-dz))).collect();
            if neighbors.is_empty(){continue;}
            let after=light_faces(c,&neighbors);
            for (i,(dx,dz)) in LIGHT_SIDES.into_iter().enumerate(){
                if faces[i]!=after[i]{self.light_repair_pending.insert(p.offset(-dx,-dz));}
            }
        }
    }

    #[cfg(feature="qa-light-boundary-closure")]
    fn repair_mark_internal(&mut self,phase1:&HashMap<ChunkPos,LightBorders>) {
        if !crate::fluid::boundary_closure_enabled(){return;}
        let table=crate::chunk::class_table();
        for (&p,faces) in phase1 {
            let Some(src)=self.chunks.get(&p) else{continue;};
            for (side,(dx,dz)) in LIGHT_SIDES.into_iter().enumerate(){
                if faces[side].is_empty(){continue;}
                let np=p.offset(-dx,-dz);
                let Some(dst)=self.chunks.get(&np) else{continue;};
                if (0..WORLD_HEIGHT).any(|y| (0..CHUNK_SIZE).any(|t|{
                    let (sx,sz,tx,tz)=match side{0=>(0,t,15,t),1=>(15,t,0,t),2=>(t,0,t,15),_=>(t,15,t,0)};
                    let previous=faces[side][(y*CHUNK_SIZE+t) as usize];
                    let now=src.light(sx,y,sz);
                    if now==previous{return false;}
                    if now.0<previous.0||now.1<previous.1{return true;}
                    let class=crate::chunk::classify(table,dst.get(tx,y,tz));
                    if class.opaque{return false;}
                    let current=dst.light(tx,y,tz);
                    let att=class.light_attenuation.max(1);
                    now.0.saturating_sub(att)>current.0||now.1.saturating_sub(att)>current.1
                })){self.light_repair_pending.insert(np);}
            }
        }
    }

    #[cfg(feature="qa-light-boundary-closure")]
    fn mark_light_repair(&mut self, positions: &[ChunkPos]) {
        if crate::fluid::boundary_closure_enabled() {
            self.light_repair_pending.extend(positions.iter().copied());
        }
    }

    #[cfg(feature="qa-light-boundary-closure")]
    pub(crate) fn take_light_repair_pending(&mut self) -> (std::collections::BTreeSet<ChunkPos>,std::collections::BTreeSet<ChunkPos>) {
        (std::mem::take(&mut self.light_repair_pending),std::mem::take(&mut self.light_repair_touched))
    }

    #[cfg(feature="qa-light-boundary-closure")]
    fn mark_light_repair_touched(&mut self,positions:&[ChunkPos]){
        if crate::fluid::boundary_closure_enabled(){self.light_repair_touched.extend(positions.iter().copied());}
    }

    /// Reavalia um chunk usando apenas a fronteira imediatamente adjacente.
    /// Retorna o conjunto de faces de saída alteradas em relação ao
    /// rascunho anterior (ou luz visível se ainda não há rascunho).
    #[cfg(feature="qa-light-boundary-closure")]
    pub(crate) fn boundary_repair_step(
        &self, pos:ChunkPos, drafts:&HashMap<ChunkPos,LightDraft>, target:&mut LightDraft,
    )->Option<(bool,u8)> {
        let chunk=self.chunks.get(&pos)?;
        let ambient=self.dimension.ambient_sky_light();
        light::recompute_draft(chunk,target,self.relight_border(pos,None,Some(FirstPass::Complete(drafts)),ambient),ambient);
        let old=drafts.get(&pos);
        let (sky,block)=old.map_or((chunk.sky_light(),chunk.block_light()),|(s,b)|(s.as_slice(),b.as_slice()));
        let changed=sky!=target.0 || block!=target.1;
        if !changed {return Some((false,0));}
        let mut faces=0;
        for side in 0..4 {
            let (start,stride)=match side {
                0=>(15,16),1=>(0,16),2=>(240,1),_=>(0,1),
            };
            if (0..WORLD_HEIGHT as usize).any(|y| (0..16).any(|t|{
                let i=y*256+start+t*stride;
                sky[i]!=target.0[i] || block[i]!=target.1[i]
            })) {faces|=1<<side;}
        }
        Some((true,faces))
    }

    #[cfg(feature="qa-light-boundary-closure")]
    pub(crate) fn boundary_repair_publish(&mut self,pos:ChunkPos,mut draft:LightDraft)->bool {
        let Some(chunk)=self.chunks.get_mut(&pos) else{return false};
        if chunk.sky_light()==draft.0 && chunk.block_light()==draft.1 {return false}
        chunk.exchange_light(&mut draft);
        true
    }

    pub(crate) fn external_light_epoch(&self) -> u64 {
        self.next_light_revision
    }

    fn relight_chunk_inner(
        &mut self,
        pos: ChunkPos,
        excluded: Option<&HashSet<ChunkPos>>,
        phase1: Option<FirstPass<'_>>,
    ) {
        let Some(mut chunk) = self.chunks.remove(&pos) else { return };
        let ambient = self.dimension.ambient_sky_light();
        light::compute_chunk_light_ambient(
            &mut chunk, &self.registry,
            self.relight_border(pos, excluded, phase1, ambient), ambient,
        );
        self.chunks.insert(pos, chunk);
    }

    fn relight_border<'a>(
        &'a self,
        pos: ChunkPos,
        excluded: Option<&HashSet<ChunkPos>>,
        phase1: Option<FirstPass<'a>>,
        ambient: Option<u8>,
    ) -> impl Fn(IVec3) -> (BlockId, u8, u8) + 'a {
        // Vizinhos resolvidos uma vez: a borda chama a closure ~15 mil
        // vezes por chunk e lookup de HashMap por chamada era a maior
        // parte do custo do relight (unidade indivisível do orçamento).
        // Direções: 0=+X, 1=-X, 2=+Z, 3=-Z.
        let dirs = LIGHT_SIDES;
        let neighbors: [Option<&Chunk>; 4] =
            dirs.map(|(dx, dz)| self.chunks.get(&pos.offset(dx, dz)));
        let neighbor_excluded: [bool; 4] = dirs.map(|(dx, dz)| {
            excluded.is_some_and(|g| g.contains(&pos.offset(dx, dz)))
        });
        let drafts: [BorderDraft<'_>; 4] = std::array::from_fn(|d| {
            let (dx, dz) = dirs[d];
            let neighbor = pos.offset(dx, dz);
            match phase1 {
                Some(FirstPass::Complete(map)) => map.get(&neighbor)
                    .map_or(BorderDraft::Live, BorderDraft::Complete),
                Some(FirstPass::Borders(map)) => map.get(&neighbor)
                    .map_or(BorderDraft::Live, |faces| BorderDraft::Face(&faces[d])),
                None => BorderDraft::Live,
            }
        });
        move |p| {
            if !(0..WORLD_HEIGHT).contains(&p.y) {
                return (AIR, 0, 0);
            }
            let cp = ChunkPos::from_world(p.x, p.z);
            let dir = match (cp.x - pos.x, cp.z - pos.z) {
                (1, 0) => 0,
                (-1, 0) => 1,
                (0, 1) => 2,
                (0, -1) => 3,
                // Próprio chunk (camadas extremas) ou diagonal: sem
                // semente, como quando o chunk está fora do mapa.
                _ => return (AIR, ambient.unwrap_or(0), 0),
            };
            if neighbor_excluded[dir] {
                return (AIR, ambient.unwrap_or(0), 0);
            }
            match neighbors[dir] {
                Some(c) => {
                    let (lx, lz) = (p.x.rem_euclid(CHUNK_SIZE), p.z.rem_euclid(CHUNK_SIZE));
                    let (sky, block) = match drafts[dir] {
                        BorderDraft::Complete((sky_arr, block_arr)) => {
                            let i = (p.y * CHUNK_SIZE * CHUNK_SIZE + lz * CHUNK_SIZE + lx)
                                as usize;
                            (sky_arr[i], block_arr[i])
                        }
                        BorderDraft::Face(face) => {
                            let t = if dir < 2 { lz } else { lx };
                            face[(p.y * CHUNK_SIZE + t) as usize]
                        }
                        BorderDraft::Live => c.light(lx, p.y, lz),
                    };
                    (c.get(lx, p.y, lz), sky, block)
                }
                None => (AIR, ambient.unwrap_or(0), 0),
            }
        }
    }

    /// Recalcula a luz de um conjunto de chunks em duas fases.
    ///
    /// Fase 1: cada chunk recalcula semeando **só** de fora do conjunto.
    /// É o que apaga luz fantasma: se a tocha da borda foi removida, o
    /// vizinho não pode semear da luz antiga que ele mesmo tinha recebido
    /// dela (senão os dois chunks ficam se realimentando para sempre).
    /// Fase 2: recalcula de novo já semeando dos vizinhos atualizados,
    /// para a luz legítima atravessar a borda dentro do conjunto.
    pub fn relight_positions(&mut self, positions: &[ChunkPos]) {
        let mut set: Vec<ChunkPos> = Vec::new();
        for &pos in positions {
            if self.chunks.contains_key(&pos) && !set.contains(&pos) {
                set.push(pos);
            }
        }
        #[cfg(feature="qa-light-boundary-closure")]
        let before=self.repair_capture_outer(&set);
        let group: HashSet<ChunkPos> = set.iter().copied().collect();
        let mut phase1 = HashMap::new();
        for &pos in &set {
            self.bump_external_light_revision(pos);
            self.relight_chunk_inner(pos, Some(&group), None);
            if let Some(chunk) = self.chunks.get(&pos) {
                phase1.insert(pos, light_faces(chunk, &group));
            }
        }
        #[cfg(feature="qa-light-boundary-closure")]
        self.mark_light_repair_touched(&set);
        for pos in set {
            self.relight_chunk_inner(pos, None, Some(FirstPass::Borders(&phase1)));
        }
        #[cfg(feature="qa-light-boundary-closure")]
        { self.repair_mark_outer(before); self.repair_mark_internal(&phase1); }
    }

    /// Recalcula a luz de um chunk e dos 4 vizinhos laterais.
    pub fn relight_area(&mut self, center: ChunkPos) {
        self.relight_positions(&[
            center,
            center.offset(1, 0),
            center.offset(-1, 0),
            center.offset(0, 1),
            center.offset(0, -1),
        ]);
    }

    /// Luz (céu, bloco) numa coordenada de mundo. Chunk não carregado
    /// responde céu aberto (15, 0): a borda do mundo ativo fica atrás da
    /// névoa, e preto seria muito mais visível que claro.
    pub fn get_light(&self, p: IVec3) -> (u8, u8) {
        if p.y >= WORLD_HEIGHT {
            return (self.dimension.ambient_sky_light().unwrap_or(15), 0);
        }
        if p.y < 0 {
            return (0, 0);
        }
        let cp = ChunkPos::from_world(p.x, p.z);
        match self.chunks.get(&cp) {
            Some(c) => c.light(p.x.rem_euclid(CHUNK_SIZE), p.y, p.z.rem_euclid(CHUNK_SIZE)),
            None => (self.dimension.ambient_sky_light().unwrap_or(15), 0),
        }
    }

    pub fn remove_chunk(&mut self, pos: ChunkPos) -> Option<Chunk> {
        let removido = self.chunks.remove(&pos);
        #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
        self.end_java_sync_pending.remove(&pos);
        if removido.is_some() {
            if self.open_barrel.is_some_and(|p| ChunkPos::from_world(p.x,p.z)==pos){self.open_barrel=None;}
            self.next_light_revision += 1;
            self.external_light_revisions.remove(&pos);
            #[cfg(feature="qa-light-boundary-closure")]
            self.mark_light_repair(&LIGHT_SIDES.map(|(dx,dz)|pos.offset(dx,dz)));
            if !self.observers.is_empty() {
                if let Some(c)=&removido {for (p,_) in crate::observer::positions(c){self.observers.remove(p);}}
            }
            if let Some(c)=&removido {self.condutores.desindexar_chunk(c);}
            self.registrar(MudancaMundo::ChunkDescarregado(pos));
        }
        removido
    }

    fn registrar(&mut self, mudanca: MudancaMundo) {
        if self.mudancas.len() >= MAX_MUDANCAS {
            self.mudancas_estouraram = true;
            return;
        }
        self.mudancas.push(mudanca);
    }

    /// Drena as mudanças desde a última drenagem. O `bool` avisa
    /// estouro do registro: nesse caso as âncoras derivadas devem
    /// ser descartadas inteiras, não invalidadas por entrada.
    pub fn drenar_mudancas(&mut self) -> (Vec<MudancaMundo>, bool) {
        let estourou = self.mudancas_estouraram;
        self.mudancas_estouraram = false;
        (std::mem::take(&mut self.mudancas), estourou)
    }

    pub fn contains_chunk(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&pos)
    }

    pub fn chunk_positions(&self) -> Vec<ChunkPos> {
        self.chunks.keys().copied().collect()
    }

    /// Garante que o chunk existe, gerando o terreno se for novo.
    pub fn ensure_chunk(&mut self, pos: ChunkPos) -> &mut Chunk {
        if !self.chunks.contains_key(&pos) {
            #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
            if self.end_java_sync.is_some(){
                if !self.try_java_sync_chunk(pos){
                    // Legacy API is infallible. Keep the scratch outside
                    // the resident world and save; the App checks the
                    // recorded failure before progressing or saving.
                    self.end_java_scratch=Some(Box::new(Chunk::new(pos)));
                    return self.end_java_scratch.as_mut().unwrap();
                }
                return self.chunks.get_mut(&pos).expect("native Java sync success");
            }
            let chunk = EndCityWorkerPlan::generate_for(self.end_city_plan.as_deref(), self.dimension, self.seed, pos);
            self.insert_chunk(chunk);
        }
        self.chunks.get_mut(&pos).expect("chunk recém-inserido")
    }

    /// Gera uma área quadrada de chunks ao redor de um centro (em chunks).
    pub fn generate_area(&mut self, center: ChunkPos, radius: i32) {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                self.ensure_chunk(ChunkPos::new(center.x + dx, center.z + dz));
            }
        }
    }

    #[cfg(feature="qa-cidade-ancestral")]
    pub fn gritador_natural(&self,p:IVec3)->bool {
        self.dimension==Dimension::Overworld && self.chunk(ChunkPos::from_world(p.x,p.z)).is_some_and(|c|
            c.gritador_natural(p.x.rem_euclid(CHUNK_SIZE),p.y,p.z.rem_euclid(CHUNK_SIZE)))
    }

    #[cfg(feature="qa-cidade-ancestral")]
    pub(crate) fn cidade_qa_em(&self,p:IVec3)->bool{
        self.dimension==Dimension::Overworld && self.chunk(ChunkPos::from_world(p.x,p.z)).is_some_and(|c|c.cidade_qa)
    }
    #[cfg(feature="qa-cidade-ancestral")]
    pub(crate) fn restaurar_cidade_qa(&mut self,cp:ChunkPos)->bool{
        if self.dimension!=Dimension::Overworld{return false;}
        self.chunks.get_mut(&cp).is_some_and(|c|{if !c.edited{return false;} c.cidade_qa=true;true})
    }

    /// Uma fase natural ativa deve sobreviver ao streaming e ao save.
    /// Marca só o chunk que já contém prova positiva, sem trocar voxels.
    #[cfg(feature="qa-cidade-ancestral")]
    pub(crate) fn fixar_gritador_ativo(&mut self,p:IVec3)->bool{
        if !self.gritador_natural(p){return false;}
        self.chunks.get_mut(&ChunkPos::from_world(p.x,p.z)).is_some_and(|c|{c.edited=true;true})
    }

    // O leitor CTS1 valida a origem contra a planta antes de restaurar.
    #[cfg(feature="qa-cidade-ancestral")]
    pub(crate) fn restaurar_gritador_natural(&mut self,p:IVec3)->bool {
        self.dimension==Dimension::Overworld && self.chunks.get_mut(&ChunkPos::from_world(p.x,p.z)).is_some_and(|c|
            c.edited && c.marcar_gritador_natural(p.x.rem_euclid(CHUNK_SIZE),p.y,p.z.rem_euclid(CHUNK_SIZE)))
    }

    pub fn get_block(&self, p: IVec3) -> BlockId {
        if !(0..WORLD_HEIGHT).contains(&p.y) {
            return AIR;
        }
        let cp = ChunkPos::from_world(p.x, p.z);
        match self.chunks.get(&cp) {
            Some(c) => c.get(
                p.x.rem_euclid(CHUNK_SIZE),
                p.y,
                p.z.rem_euclid(CHUNK_SIZE),
            ),
            None => AIR,
        }
    }

    fn observer_edit(&mut self,p:IVec3,old:BlockId,id:BlockId) {
        use crate::observer as o;
        let before=o::state(old);
        let after=o::state(id);
        if old==crate::block::BREWING_STAND{self.observers.brewing_edits.remove(&p);}
        // Mudanças de saída avisam também os receptores de um cubo
        // conduzido, inclusive quando quebramos o observador ligado.
        if before!=after{
            if let Some(s)=before.filter(|s|s.powered){self.observers.dirty_outputs.insert(p+o::offset(s.facing^1));}
            if let Some(s)=after.filter(|s|s.powered){self.observers.dirty_outputs.insert(p+o::offset(s.facing^1));}
        }
        if before.map(|s|s.facing)!=after.map(|s|s.facing){
            if before.is_some(){self.observers.remove(p);}
            if let Some(s)=after{
                self.observers.insert(p,s.facing);
                if s.powered{self.observers.schedule(p);}
            }
        }
        // Early out is constant when there are no observers at all.
        self.observer_sensor_edit(p);
        if !self.observers.is_empty() {
            // Instrumento do bloco musical é propriedade de estado
            // derivada do bloco de baixo (e da cabeça no topo): trocar
            // um dos dois muda o estado observado sem trocar o ID.
            let above=p+IVec3::new(0,1,0);let below=p+IVec3::new(0,-1,0);
            if crate::note_block::is_note(self.get_block(above)) {
                let cover=self.get_block(above+IVec3::new(0,1,0));
                if crate::note_block::selected(old,cover).zip(crate::note_block::selected(id,cover)).is_some_and(|(a,b)|a!=b){
                    self.observer_sensor_edit(above);
                }
            }
            if crate::note_block::is_note(self.get_block(below)) {
                let base=self.get_block(below+IVec3::new(0,-1,0));
                if crate::note_block::selected(base,old).zip(crate::note_block::selected(base,id)).is_some_and(|(a,b)|a!=b){
                    self.observer_sensor_edit(below);
                }
            }
            // Forma do trilho é propriedade de estado derivada dos
            // vizinhos: colocar/retirar um trilho ao lado muda a
            // forma (reta/curva/rampa) sem trocar o ID da célula
            // observada. Só consulta células vigiadas por observador.
            for dy in -1..=1{for dz in -1..=1{for dx in -1..=1{
                if dx==0&&dy==0&&dz==0{continue;}
                let cell=p+IVec3::new(dx,dy,dz);
                if self.observers.watched_faces(cell)==0||!crate::block::is_rail(self.get_block(cell)){continue;}
                let at=[cell.x,cell.y,cell.z];
                let before=crate::block::rail_shape_at(|c|if c==[p.x,p.y,p.z]{old}else{self.get_block(IVec3::new(c[0],c[1],c[2]))},at);
                let after=crate::block::rail_shape_at(|c|self.get_block(IVec3::new(c[0],c[1],c[2])),at);
                if before!=after{self.observer_sensor_edit(cell);}
            }}}
        }
    }

    /// Mudança de estado sem troca de ID (tampa de barril/caixa de
    /// shulker aberta etc.): avisa quem observa a célula.
    pub(crate) fn notify_observer_sensor(&mut self,p:IVec3){
        self.observer_sensor_edit(p);
    }

    /// Agenda o pulso de um observador já colocado (movido por pistão).
    pub(crate) fn schedule_observer(&mut self,p:IVec3){
        self.observers.schedule(p);
    }

    fn observer_sensor_edit(&mut self,p:IVec3){
        use crate::observer as o;
        if self.observers.is_empty(){return;}
        let mut watched=self.observers.watched_faces(p);
        while watched!=0{
            let face=watched.trailing_zeros()as u8;watched&=watched-1;
            let candidate=p+o::offset(face^1);
            if o::state(self.get_block(candidate)).is_some_and(|s|s.facing==face&&!s.powered){
                self.observers.schedule(candidate);
            }
        }
    }

    /// Apenas HAS_BOTTLE_0/1/2 são estados do bloco do suporte.
    /// A carga de combustível e o inventário pertencem ao BlockEntity.
    pub(crate) fn note_observer_brewing(&mut self,p:IVec3,before:u8,after:u8){
        if (before&0b111)==(after&0b111)||self.get_block(p)!=crate::block::BREWING_STAND{return;}
        // Mudança de estado imediata, como qualquer outra: o
        // observador agenda na hora (2 ticks), sem esperar o flush
        // do próximo tick de redstone. Ida/volta com pulso pendente
        // não reagenda nem cancela, igual ao vanilla.
        self.observer_sensor_edit(p);
    }

    pub(crate) fn flush_observer_brewing(&mut self){
        if self.observers.brewing_edits.is_empty(){return;}
        let mut changes:Vec<_>=std::mem::take(&mut self.observers.brewing_edits).into_keys().collect();
        changes.sort_unstable_by_key(|p|(p.x,p.y,p.z));
        for p in changes{
            if self.get_block(p)==crate::block::BREWING_STAND{self.observer_sensor_edit(p);}
        }
    }

    fn replace_observer_chunk(&mut self,chunk:&Chunk){
        #[cfg(feature="qa-masmorra")] if self.dimension==Dimension::Overworld{self.masmorra.indexar(self.seed,chunk);}
        self.condutores.indexar_chunk(chunk,self.chunks.get(&chunk.pos));
        if let Some(old)=self.chunks.get(&chunk.pos){
            if !self.observers.is_empty(){
                for (p,_) in crate::observer::positions(old){self.observers.remove(p);}
            }
        }
        for (p,s) in crate::observer::positions(chunk){self.observers.insert(p,s.facing);}
    }

    /// Coloca bloco; cria o chunk (vazio, sem geração) se ainda não existir,
    /// para edição nunca falhar silenciosamente. Retorna o bloco anterior.
    pub fn set_block(&mut self, p: IVec3, id: BlockId) -> BlockId {
        if !(0..WORLD_HEIGHT).contains(&p.y) {
            return AIR;
        }
        #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
        if self.end_java_sync.is_some()&&!self.try_java_sync_chunk(ChunkPos::from_world(p.x,p.z)){return self.get_block(p);}
        #[cfg(feature="qa-mycelium-native")]
        let id=crate::mycelium_native::normalize_at(self,p,id);
        let old = self.get_block(p);
        if old == id {
            return old;
        }
        if self.open_barrel==Some(p){self.open_barrel=None;}
        if crate::bee::HivePose::from_id(old).is_some() && crate::bee::HivePose::from_id(id).is_none(){
            let mut bees=std::mem::take(&mut self.bees);bees.remove(self,p,true);self.bees=bees;
        }else if crate::bee::HivePose::from_id(old).is_none() && crate::bee::HivePose::from_id(id).is_some(){
            if !self.bees.place(p){return old;}
            if crate::bee::HivePose::from_id(id).is_some_and(|h|h.full){self.bees.hives.get_mut(&p).unwrap().honey=crate::bee::HONEY_MAX;}
        }
        #[cfg(feature="experimental-jukebox")]
        self.jukebox_block_replaced(p,old);
        if crate::sign::SignPose::from_id(old).is_some(){self.sign_texts.remove(&p);}
        if crate::sign::SignPose::from_id(id).is_some(){self.sign_texts.entry(p).or_default();}
        if !crate::vela_corda::has_candle_color(id){self.candle_colors.remove(&p);}
        if crate::vela_corda::is_lit_candle(id){self.lit_candles.insert(p);}
        else{self.lit_candles.remove(&p);}
        if !crate::cobre::oxidavel(id){self.cobre_estados.remove(&p);}
        if crate::cobre::is_para_raios(id){self.para_raios.insert(p);}
        else{self.para_raios.remove(&p);}
        if matches!(old, crate::block::FURNACE | crate::block::SMOKER) {
            self.set_furnace_lit(p, false);
        }
        if !self.ship_treasures.is_empty() && crate::block::is_chest(old) && !crate::block::is_chest(id) {
            self.resolve_ship_treasure(p);
        }
        #[cfg(feature="qa-cidade-ancestral")]
        if old==crate::cidade_ancestral::GRITADOR {crate::cidade_ancestral::remover_gritador(self,p);}
        let cp = ChunkPos::from_world(p.x, p.z);
        let chunk = self.chunks.entry(cp).or_insert_with(|| Chunk::new(cp));
        chunk.set(p.x.rem_euclid(CHUNK_SIZE), p.y, p.z.rem_euclid(CHUNK_SIZE), id);
        #[cfg(feature="qa-composter-common-native")]
        if old==crate::block::COMPOSTER&&id!=old{self.common_composters.remove(p);}
        self.condutores.editar(p,old,id);
        #[cfg(feature="qa-masmorra")] self.masmorra.editar(p,old,id);
        chunk.edited = true;
        self.dispensers.edit(p,old,id);
        #[cfg(feature="qa-spawn-egg-spawner-profile")]
        if old==crate::block::EGG_CONFIGURED_SPAWNER&&id!=old{self.egg_spawner_clocks.remove(&(p.x,p.y,p.z));}
        self.observer_edit(p,old,id);
        self.registrar(MudancaMundo::Edicao(p));
        #[cfg(feature="qa-mycelium-native")]
        if let Some((below,next))=crate::mycelium_native::below_update(self,p){self.set_block_quiet(below,next);}
        // Luz localizada: chunks afetados + vizinhos deles (a luz anda no
        // máximo 15 blocos, então nunca passa disso), em duas fases para
        // não deixar luz fantasma ao apagar uma fonte na borda.
        let mut positions = Vec::new();
        for pos in crate::meshing::affected_chunks(p) {
            positions.push(pos);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                positions.push(pos.offset(dx, dz));
            }
        }
        self.relight_positions(&positions);
        old
    }

    /// Coloca bloco sem recalcular luz (lote de fluidos): quem chama
    /// religa uma vez no fim com `relight_positions`. Sem isso, cada
    /// célula de água espalhando religava vários chunks inteiros.
    pub fn set_block_quiet(&mut self, p: IVec3, id: BlockId) -> BlockId {
        if !(0..WORLD_HEIGHT).contains(&p.y) {
            return AIR;
        }
        #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
        if self.end_java_sync.is_some()&&!self.try_java_sync_chunk(ChunkPos::from_world(p.x,p.z)){return self.get_block(p);}
        #[cfg(feature="qa-mycelium-native")]
        let id=crate::mycelium_native::normalize_at(self,p,id);
        let old = self.get_block(p);
        if old == id {
            return old;
        }
        if self.open_barrel==Some(p){self.open_barrel=None;}
        if crate::bee::HivePose::from_id(old).is_some() && crate::bee::HivePose::from_id(id).is_none(){
            let mut bees=std::mem::take(&mut self.bees);bees.remove(self,p,true);self.bees=bees;
        }else if crate::bee::HivePose::from_id(old).is_none() && crate::bee::HivePose::from_id(id).is_some(){
            if !self.bees.place(p){return old;}
            if crate::bee::HivePose::from_id(id).is_some_and(|h|h.full){self.bees.hives.get_mut(&p).unwrap().honey=crate::bee::HONEY_MAX;}
        }
        #[cfg(feature="experimental-jukebox")]
        self.jukebox_block_replaced(p,old);
        if crate::sign::SignPose::from_id(old).is_some(){self.sign_texts.remove(&p);}
        if crate::sign::SignPose::from_id(id).is_some(){self.sign_texts.entry(p).or_default();}
        if !crate::vela_corda::has_candle_color(id){self.candle_colors.remove(&p);}
        if crate::vela_corda::is_lit_candle(id){self.lit_candles.insert(p);}
        else{self.lit_candles.remove(&p);}
        if !crate::cobre::oxidavel(id){self.cobre_estados.remove(&p);}
        if crate::cobre::is_para_raios(id){self.para_raios.insert(p);}
        else{self.para_raios.remove(&p);}
        if matches!(old, crate::block::FURNACE | crate::block::SMOKER) {
            self.set_furnace_lit(p, false);
        }
        if !self.ship_treasures.is_empty() && crate::block::is_chest(old) && !crate::block::is_chest(id) {
            self.resolve_ship_treasure(p);
        }
        #[cfg(feature="qa-cidade-ancestral")]
        if old==crate::cidade_ancestral::GRITADOR {crate::cidade_ancestral::remover_gritador(self,p);}
        let cp = ChunkPos::from_world(p.x, p.z);
        let chunk = self.chunks.entry(cp).or_insert_with(|| Chunk::new(cp));
        chunk.set(p.x.rem_euclid(CHUNK_SIZE), p.y, p.z.rem_euclid(CHUNK_SIZE), id);
        #[cfg(feature="qa-composter-common-native")]
        if old==crate::block::COMPOSTER&&id!=old{self.common_composters.remove(p);}
        self.condutores.editar(p,old,id);
        #[cfg(feature="qa-masmorra")] self.masmorra.editar(p,old,id);
        chunk.edited = true;
        self.dispensers.edit(p,old,id);
        #[cfg(feature="qa-spawn-egg-spawner-profile")]
        if old==crate::block::EGG_CONFIGURED_SPAWNER&&id!=old{self.egg_spawner_clocks.remove(&(p.x,p.y,p.z));}
        self.observer_edit(p,old,id);
        self.registrar(MudancaMundo::Edicao(p));
        #[cfg(feature="qa-mycelium-native")]
        if let Some((below,next))=crate::mycelium_native::below_update(self,p){self.set_block_quiet(below,next);}
        old
    }

    pub(crate) fn set_open_barrel(&mut self, at: Option<IVec3>) -> bool {
        let next = at.filter(|&p| self.is_resident(p) && crate::barrel::is_barrel(self.get_block(p)));
        if self.open_barrel == next { return false; }
        let previous = self.open_barrel;
        self.open_barrel = next;
        // OPEN é propriedade de estado do barril no vanilla:
        // abrir/fechar dispara observador voltado para ele.
        if let Some(p) = previous { self.observer_sensor_edit(p); }
        if let Some(p) = next { self.observer_sensor_edit(p); }
        true
    }

    pub(crate) fn open_barrel_cell(&self, cp: ChunkPos) -> Option<[i32;3]> {
        let p = self.open_barrel?;
        if ChunkPos::from_world(p.x,p.z)!=cp || !self.is_resident(p) || !crate::barrel::is_barrel(self.get_block(p)){return None;}
        let (ox,oz)=cp.origin();
        Some([p.x-ox,p.y,p.z-oz])
    }

    pub(crate) fn set_furnace_lit(&mut self, p: IVec3, lit: bool) {
        if !(0..WORLD_HEIGHT).contains(&p.y) { return; }
        let cp = ChunkPos::from_world(p.x, p.z);
        let (ox, oz) = cp.origin();
        let cell = [p.x - ox, p.y, p.z - oz];
        let was_lit=self.lit_furnace_cells.get(&cp).is_some_and(|cells|cells.binary_search(&cell).is_ok());
        if lit {
            let cells = self.lit_furnace_cells.entry(cp).or_default();
            if let Err(index) = cells.binary_search(&cell) {
                cells.insert(index, cell);
            }
        } else if let Some(cells) = self.lit_furnace_cells.get_mut(&cp) {
            if let Ok(index) = cells.binary_search(&cell) { cells.remove(index); }
            if cells.is_empty() { self.lit_furnace_cells.remove(&cp); }
        }
        if was_lit!=lit {self.observer_sensor_edit(p);}
    }

    pub(crate) fn lit_furnace_cells(&self, cp: ChunkPos) -> &[[i32; 3]] {
        self.lit_furnace_cells.get(&cp).map_or(&[], Vec::as_slice)
    }

    #[cfg(feature = "render")]
    pub(crate) fn restore_furnace_lights(&mut self, states: &HashMap<IVec3, crate::furnace::FurnaceState>) {
        self.lit_furnace_cells.clear();
        // Reconstrução de cache após carregar não é alteração de
        // bloco no mundo; não deve disparar um observador.
        for (&p, state) in states {
            if state.is_burning() && (0..WORLD_HEIGHT).contains(&p.y) {
                let cp=ChunkPos::from_world(p.x,p.z);
                let (ox,oz)=cp.origin();
                self.lit_furnace_cells.entry(cp).or_default().push([p.x-ox,p.y,p.z-oz]);
            }
        }
        for cells in self.lit_furnace_cells.values_mut(){cells.sort_unstable();cells.dedup();}
    }

    pub fn is_solid(&self, p: IVec3) -> bool {
        self.registry.get(self.get_block(p)).solid
    }

    /// Caixas de colisão do bloco nesta posição, em coordenadas de mundo
    /// (vazio se não colide). Porta fina, laje, escada, cama e baú colidem
    /// pela forma deles, não pelo cubo inteiro.
    pub fn collision_boxes(&self, p: IVec3) -> Vec<crate::math::Aabb> {
        let mut boxes = self.own_collision_boxes(p);
        // Cerca/muro/portão fechado colidem até 1,5: a metade de
        // cima da caixa mora na célula acima da deles. Sem incluir
        // a extensão do bloco de baixo, quem pula (pés acima da
        // célula da cerca) atravessava — a física só olha as
        // células que o corpo ocupa.
        let below = IVec3::new(p.x, p.y - 1, p.z);
        for shape in self.own_collision_boxes(below) {
            if shape.max.y > p.y as f32 {
                boxes.push(shape);
            }
        }
        boxes
    }

    fn own_collision_boxes(&self, p: IVec3) -> Vec<crate::math::Aabb> {
        let id = self.get_block(p);
        if !self.registry.get(id).solid {
            return Vec::new();
        }
        #[cfg(any(all(test,feature="qa-composter-shape"),feature="qa-composter-runtime"))]
        if id==crate::block::COMPOSTER&&self.qa_composter.as_ref().and_then(|r|r.analog(self,p)).is_some(){return crate::composter_shape::collision(p).to_vec();}
        #[cfg(feature="qa-composter-common-shape")]
        if id==crate::block::COMPOSTER&&self.common_composter_state(p).is_some(){return crate::composter_shape::collision(p).to_vec();}
        if id==crate::block::HONEY_BLOCK{return vec![crate::honey::shape_qa(p)];}
        // Cerca/muro/portão fechado colidem até 1,5 (ver
        // `collision_shape_boxes`); os vizinhos decidem os braços.
        let mut neighbors = [crate::block::AIR; 4];
        let mut opaque_full = [false; 4];
        for facing in 0..4u8 {
            let (dx, dz) = crate::block::facing_offset(facing);
            let neighbor = IVec3::new(p.x + dx, p.y, p.z + dz);
            let nid = self.get_block(neighbor);
            neighbors[facing as usize] = nid;
            opaque_full[facing as usize] =
                self.registry.get(nid).opaque && crate::block::is_full_cube(nid);
        }
        crate::block::collision_shape_boxes(id, neighbors, opaque_full)
            .into_iter()
            .map(|(min, max)| crate::math::Aabb {
                min: crate::math::Vec3::new(p.x as f32 + min[0], p.y as f32 + min[1], p.z as f32 + min[2]),
                max: crate::math::Vec3::new(p.x as f32 + max[0], p.y as f32 + max[1], p.z as f32 + max[2]),
            })
            .collect()
    }

    /// Topo sólido mais alto dentro da célula (para drops pousarem em
    /// laje/escada na altura certa). None se não colide.
    pub fn collision_top(&self, p: IVec3) -> Option<f32> {
        self.collision_boxes(p).iter().map(|b| b.max.y).fold(None, |acc: Option<f32>, y| {
            Some(acc.map_or(y, |a| a.max(y)))
        })
    }

    /// Altura do bloco sólido mais alto na coluna (x, z), ou -1 se não houver.
    pub fn surface_height(&self, x: i32, z: i32) -> i32 {
        let Some(chunk) = self.chunks.get(&ChunkPos::from_world(x, z)) else {
            return -1;
        };
        let lx = x.rem_euclid(CHUNK_SIZE);
        let lz = z.rem_euclid(CHUNK_SIZE);
        chunk.surface_height(lx,lz,&self.registry)
    }
}


#[cfg(feature="experimental-jukebox")]
impl World {
    pub fn set_jukebox_catalog(&mut self,catalog:&crate::jukebox::SongCatalog){
        self.jukebox_catalog=catalog.clone();
    }
    pub fn jukebox_anchor(&self,pos:IVec3)->crate::jukebox::Anchor{
        crate::jukebox::Anchor{dimension:self.dimension,pos}
    }
    pub fn jukebox_record(&self,pos:IVec3)->Option<crate::jukebox::Record>{
        self.jukeboxes.record(self.jukebox_anchor(pos))
    }
    pub fn jukebox_redstone(&self,pos:IVec3)->u8{
        if self.get_block(pos)!=crate::jukebox::JUKEBOX_BLOCK{return 0;}
        self.jukeboxes.redstone(self.jukebox_anchor(pos),&self.jukebox_catalog)
    }
    pub fn jukebox_comparator(&self,pos:IVec3)->u8{
        if self.get_block(pos)!=crate::jukebox::JUKEBOX_BLOCK{return 0;}
        self.jukeboxes.comparator(self.jukebox_anchor(pos),&self.jukebox_catalog)
    }
    pub fn jukebox_insert(&mut self,pos:IVec3,slot:&mut Option<crate::item::ItemStack>,mode:crate::survival::GameMode)->Option<crate::jukebox::Playback>{
        if !self.is_resident(pos)||self.get_block(pos)!=crate::jukebox::JUKEBOX_BLOCK{return None;}
        let anchor=self.jukebox_anchor(pos);
        let event=self.jukeboxes.insert_player(anchor,slot,&self.jukebox_catalog,mode);
        if event.is_some(){self.observer_sensor_edit(pos);}event
    }
    pub fn jukebox_automation_insert(&mut self,pos:IVec3,slot:&mut Option<crate::item::ItemStack>)->Option<crate::jukebox::Playback>{
        if !self.is_resident(pos)||self.get_block(pos)!=crate::jukebox::JUKEBOX_BLOCK{return None;}
        let a=self.jukebox_anchor(pos);
        let event=self.jukeboxes.insert_automation(a,slot,&self.jukebox_catalog);
        if event.is_some(){self.observer_sensor_edit(pos);}event
    }
    pub fn jukebox_automation_extract(&mut self,pos:IVec3,slots:&mut [Option<crate::item::ItemStack>])->bool{
        if !self.is_resident(pos)||self.get_block(pos)!=crate::jukebox::JUKEBOX_BLOCK{return false;}
        let a=self.jukebox_anchor(pos);
        let extracted=self.jukeboxes.extract_automation(a,slots,&self.jukebox_catalog);
        if extracted{self.observer_sensor_edit(pos);}extracted
    }
    /// Ejeção/remoção de bloco. Chamador é responsável por um drop,
    /// atualização de redstone e notificar transportador de áudio.
    pub fn jukebox_eject(&mut self,pos:IVec3)->Option<crate::jukebox::Ejected>{
        let a=self.jukebox_anchor(pos);let record=self.jukeboxes.eject(a);
        if record.is_some(){self.observer_sensor_edit(pos);}record
    }
    /// Tirar o bloco transfere o disco atomicamente, antes de outra
    /// jukebox ocupar a mesma posição. Não altera loot de explosão:
    /// é o conteúdo de um block entity, não o drop do bloco.
    fn jukebox_block_replaced(&mut self,pos:IVec3,old:BlockId){
        if old!=crate::jukebox::JUKEBOX_BLOCK{return;}
        if let Some(record)=self.jukebox_eject(pos){self.jukebox_removals.push((pos,record));}
    }
    pub fn has_jukebox_removals(&self)->bool{!self.jukebox_removals.is_empty()}
    pub fn take_jukebox_removals(&mut self)->Vec<(IVec3,crate::jukebox::Ejected)>{
        std::mem::take(&mut self.jukebox_removals)
    }
    pub fn tick_jukeboxes(&mut self,active:impl Fn(ChunkPos)->bool)->Vec<crate::jukebox::Playback>{
        let chunks=&self.chunks;
        self.jukeboxes.tick(self.dimension,&self.jukebox_catalog,|p|{
            let cp=ChunkPos::from_world(p.x,p.z);
            active(cp)&&chunks.get(&cp).is_some_and(|c|c.get(p.x.rem_euclid(CHUNK_SIZE),p.y,p.z.rem_euclid(CHUNK_SIZE))==crate::jukebox::JUKEBOX_BLOCK)
        })
    }
    pub(crate) fn jukebox_orphans(&self)->Vec<IVec3>{
        let mut rows:Vec<_>=self.jukeboxes.occupied.keys().filter_map(|a|{
            (self.is_resident(a.pos)&&self.get_block(a.pos)!=crate::jukebox::JUKEBOX_BLOCK).then_some(a.pos)
        }).collect();rows.sort_unstable_by_key(|p|(p.x,p.y,p.z));rows
    }
}

#[cfg(feature="qa-spawn-egg-spawner-profile")]
impl World{
    pub(crate) const EGG_SPAWNER_CAP:usize=256;
    pub(crate) fn egg_spawner_key(p:IVec3)->(i32,i32,i32){(p.x,p.y,p.z)}
    /// Only signed fixture or explicitly selected owned block placement.
    /// A new cage has the source pig id and Delay=20, not legacy blaze AI.
    pub(crate) fn place_egg_spawner_qa(&mut self,p:IVec3,tick:u64)->bool{
        if self.seed!=crate::save::spawn_egg_profile::SEED||self.dimension!=Dimension::Overworld||!self.is_resident(p)||self.get_block(p)!=AIR
            ||self.egg_spawner_clocks.len()>=Self::EGG_SPAWNER_CAP||self.egg_spawner_clocks.contains_key(&Self::egg_spawner_key(p)){return false}
        self.set_block_quiet(p,crate::block::EGG_CONFIGURED_SPAWNER);
        let Some(clock)=crate::egg_spawner_clock::Clock::new(self,p,crate::spawn_egg::PIG,tick)else{self.set_block_quiet(p,AIR);return false};
        self.egg_spawner_clocks.insert(Self::egg_spawner_key(p),clock);true
    }
    /// Section summaries are only a coarse negative filter. Exact voxel
    /// identity, including unknown/duplicate markers, checked on save/load.
    pub(crate) fn egg_spawner_voxels(&self)->Option<Vec<IVec3>>{
        let mut rows=Vec::new();
        for chunk in self.chunks(){
            let (cx,cz)=chunk.pos.origin();
            for (n,summary) in chunk.section_summaries().iter().enumerate(){
                if !summary.any_id(|id|id==crate::block::EGG_CONFIGURED_SPAWNER){continue}
                let start=n*crate::chunk::SECTION_VOLUME;let blocks=&chunk.blocks()[start..start+crate::chunk::SECTION_VOLUME];
                for (i,&id) in blocks.iter().enumerate(){if id==crate::block::EGG_CONFIGURED_SPAWNER{
                    if !chunk.edited||rows.len()>=Self::EGG_SPAWNER_CAP{return None}
                    let j=start+i;rows.push(IVec3::new(cx+(j%16)as i32,(j/256)as i32,cz+((j/16)%16)as i32));
                }}
            }
        }
        rows.sort_unstable_by_key(|p|Self::egg_spawner_key(*p));Some(rows)
    }
    pub(crate) fn egg_spawner_valid(&self)->bool{
        let Some(voxels)=self.egg_spawner_voxels()else{return false};
        if voxels.len()!=self.egg_spawner_clocks.len(){return false}
        self.egg_spawner_clocks.iter().zip(voxels).all(|((&k,c),p)|k==Self::egg_spawner_key(p)&&c.anchor==p&&c.valid(self))
    }
    pub(crate) fn set_egg_spawner_clocks(&mut self,rows:&[crate::egg_spawner_clock::Clock])->bool{
        let Some(voxels)=self.egg_spawner_voxels()else{return false};
        if rows.len()!=voxels.len()||rows.iter().zip(&voxels).any(|(c,p)|c.anchor!=*p||!c.valid(self)){return false}
        let map=rows.iter().map(|&r|(Self::egg_spawner_key(r.anchor),r)).collect();self.egg_spawner_clocks=map;true
    }
}


// Exclusive MCD read-only ordinary projection. Exhaustive literal over all
// 51 active World fields; adding an active field must break this compile,
// not silently omit a new persistent claim. Do not mutate the live World.
#[cfg(any(feature="qa-cartography-table-native-durable",feature="qa-cartography-table-native-zoom"))]
impl World{
    pub(crate) fn mcd_plain_projection(&self,_permit:&crate::launch_root::cartography_table_native::Permit)->Result<Self,String>{
        use crate::cartography_table_native as t;
        if !t::world_shape(self,true){return Err("MCD live table geometry".into());}
        let registry=BlockRegistry::new();if registry.len()!=3634||self.registry.len()!=4207
            ||(0..3634).any(|id|registry.get(BlockId(id))!=self.registry.get(BlockId(id))){return Err("MCD ordinary registry prefix".into());}
        let c=self.chunks.get(&t::CP).ok_or("MCD resident chunk")?;
        // Chunk::set can clear stamps at the edited cell. Require exact
        // authored absence before cloning and masking the sole private ID.
        if !c.edited||c.natural_dispensers().next().is_some()||c.river_columns().is_some()||c.aquifer_perimeter().is_some(){return Err("MCD unexpected chunk provenance".into());}
        // These two runtime queues intentionally have no production Clone.
        // Their native serializer-visible entries/timers are all required
        // empty, with no pending inventory/orphan/brewing side effect.
        if !self.observers.is_empty()||self.observers.records().next().is_some()||!self.observers.dirty_outputs.is_empty()||!self.observers.brewing_edits.is_empty()
            ||!self.observers.valid(|p|self.get_block(p))||!self.dispensers.inventories.is_empty()||!self.dispensers.orphaned.is_empty()
            ||self.dispensers.records().next().is_some()||!self.dispensers.valid(self,&crate::item::ItemRegistry::new()){
            return Err("MCD unsupported observer/dispenser records".into());}
        if self.restock_clock.is_some()||self.villager_farm.is_some()||self.villager_breed.is_some()||self.end_city_plan.is_some()
            ||self.cerco!=crate::cerco::Estado::default()||!self.condutores.is_empty()||self.bees!=crate::bee::Colony::default()
            ||!self.farm_archive.is_empty()||!self.pig_saddle_ids.is_empty()||!self.wolf_archive.is_empty()||!self.armadillo_archive.is_empty()||!self.witch_archive.is_empty()
            ||!self.slime_archive.is_empty()||!self.husk_archive.is_empty()||!self.cave_spider_archive.is_empty()||!self.stray_archive.is_empty()
            ||!self.drop_archive.is_empty()||!self.orb_archive.is_empty()||!self.boat_archive.is_empty()||!self.horse_archive.is_empty()
            ||!self.cart_archive.is_empty()||!self.cod_archive.is_empty()||!self.squid_archive.is_empty()||!self.campfire_archive.is_empty()
            ||!self.falling_archive.is_empty()||!self.item_frames.is_empty()||!self.paintings.is_empty()||!self.sign_texts.is_empty()
            ||!self.candle_colors.is_empty()||!self.lit_candles.is_empty()||!self.cobre_estados.is_empty()||!self.para_raios.is_empty()
            ||!self.cobre_pendentes.is_empty()||self.cobre_relogio!=0.||!self.leash_archive.is_empty()||!self.armor_stands.is_empty()||!self.ship_treasures.is_empty(){
            return Err("MCD unexpected serializable World claims".into());}
        let mut chunks=self.chunks.clone();
        chunks.get_mut(&t::CP).unwrap().set(t::TARGET.x,t::TARGET.y,t::TARGET.z,AIR);
        let projected=Self{
            cerco:self.cerco.clone(),
            condutores:self.condutores.clone(),
            seed:self.seed.clone(),
            dimension:self.dimension.clone(),
            restock_clock:self.restock_clock.clone(),
            villager_farm:self.villager_farm.clone(),
            villager_breed:self.villager_breed.clone(),
            open_barrel:self.open_barrel.clone(),
            lit_furnace_cells:self.lit_furnace_cells.clone(),
            end_city_plan:self.end_city_plan.clone(),
            chorus_pending_support:self.chorus_pending_support.clone(),
            farm_archive:self.farm_archive.clone(),
            pig_saddle_ids:self.pig_saddle_ids.clone(),
            wolf_archive:self.wolf_archive.clone(),
            armadillo_archive:self.armadillo_archive.clone(),
            witch_archive:self.witch_archive.clone(),
            slime_archive:self.slime_archive.clone(),
            husk_archive:self.husk_archive.clone(),
            cave_spider_archive:self.cave_spider_archive.clone(),
            stray_archive:self.stray_archive.clone(),
            drop_archive:self.drop_archive.clone(),
            orb_archive:self.orb_archive.clone(),
            boat_archive:self.boat_archive.clone(),
            horse_archive:self.horse_archive.clone(),
            cart_archive:self.cart_archive.clone(),
            cod_archive:self.cod_archive.clone(),
            squid_archive:self.squid_archive.clone(),
            campfire_archive:self.campfire_archive.clone(),
            bees:self.bees.clone(),
            falling_archive:self.falling_archive.clone(),
            item_frames:self.item_frames.clone(),
            paintings:self.paintings.clone(),
            sign_texts:self.sign_texts.clone(),
            candle_colors:self.candle_colors.clone(),
            lit_candles:self.lit_candles.clone(),
            cobre_estados:self.cobre_estados.clone(),
            para_raios:self.para_raios.clone(),
            cobre_pendentes:self.cobre_pendentes.clone(),
            cobre_relogio:self.cobre_relogio.clone(),
            leash_archive:self.leash_archive.clone(),
            armor_stands:self.armor_stands.clone(),
            ship_treasures:self.ship_treasures.clone(),
            external_light_revisions:self.external_light_revisions.clone(),
            next_light_revision:self.next_light_revision.clone(),
            arrival_light_remesh:self.arrival_light_remesh.clone(),
            mudancas:self.mudancas.clone(),
            mudancas_estouraram:self.mudancas_estouraram.clone(),
            registry,chunks,observers:Default::default(),dispensers:Default::default(),
        };
        if !t::world_shape(&projected,false)||!t::world_shape(self,true){return Err("MCD exact projection mask".into());}
        Ok(projected)
    }
}


#[cfg(all(test,feature="qa-cartography-table-native-durable"))]
#[test]
fn mcd_closed_projection_exact_and_nonempty_claims_refuse(){
    use crate::cartography_table_native as t;
    let permit=crate::launch_root::cartography_table_native::test_permit();
    let a=t::author("durable-initial").unwrap();let mut initial=t::durable_open(&a,&permit).unwrap().initial;
    // Codec projection fixture only; user-facing placement is proved by
    // actual native ray/use_right/debit/remesh in the separate OS process.
    initial.world.set_block_quiet(t::TARGET,t::BLOCK);
    initial.player.survival.inventory.slots[0]=None;
    let w=&mut initial.world;
    let projected=w.mcd_plain_projection(&permit).unwrap();
    assert!(t::world_shape(w,true)&&t::world_shape(&projected,false));
    assert_eq!(crate::save::game_to_bytes(&projected,Some(&initial.player),&HashMap::new()),t::author("plain").unwrap());
    w.cerco.pressagio=1.;assert!(w.mcd_plain_projection(&permit).is_err());w.cerco=Default::default();
    w.bees.next_id=1;assert!(w.mcd_plain_projection(&permit).is_err());w.bees=Default::default();
    w.cobre_relogio=1.;assert!(w.mcd_plain_projection(&permit).is_err());w.cobre_relogio=0.;
    w.candle_colors.insert(t::TARGET,1);assert!(w.mcd_plain_projection(&permit).is_err());w.candle_colors.clear();
    w.observers.insert(t::TARGET,0);assert!(w.mcd_plain_projection(&permit).is_err());w.observers=Default::default();
    w.dispensers.inventories.insert(t::TARGET,Default::default());assert!(w.mcd_plain_projection(&permit).is_err());w.dispensers=Default::default();
    w.dispensers.orphaned.push((t::TARGET,crate::item::ItemStack::new(&initial.registry,t::ITEM,1)));assert!(w.mcd_plain_projection(&permit).is_err());w.dispensers.orphaned.clear();
    assert!(t::world_shape(w,true));assert_eq!(crate::save::game_to_bytes(&w.mcd_plain_projection(&permit).unwrap(),Some(&initial.player),&HashMap::new()),t::author("plain").unwrap());
    println!("MCD_CLOSED_PROJECTION_OK active_fields=51 sole_clone_mask=1 actual_plain_exact=1 unsupported_claims_refused=7 no_live_mutation=1");
}
