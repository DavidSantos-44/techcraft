//! Persistência da cidade do End em envelopes distintos para QA e
//! mundos novos verificados. Não migra nem adota saves legados.

use super::{crc32, game_from_bytes, save_version_of, Dimension, SaveError, SaveGame, MAGIC};
use crate::end_city_scene::{ship_progression::VerifiedShipPlan, CityPlanError, EndCityWorkerPlan};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(all(test,feature="qa-end-city-region-catalog"))]
pub(crate) mod archipelago_qa;

pub const QA_CITY_SLUG: &str = "qa-cidade-streaming";
pub const QA_CITY_ROOT_ENV: &str = "TECHCRAFT_QA_CIDADE_STREAMING_ROOT";

/// O lançador só habilita o save v35 do seu mundo descartável exato.
pub fn is_qa_city_save(path: &Path, root: &Path) -> bool {
    if !root.is_absolute()
        || path.file_name().and_then(|p| p.to_str()) != Some(SAVE_NAME)
        || path
            .parent()
            .and_then(Path::file_name)
            .and_then(|p| p.to_str())
            != Some(QA_CITY_SLUG)
    {
        return false;
    }
    let Ok(root) = root.canonicalize() else {
        return false;
    };
    let expected = root.join("mundos").join(QA_CITY_SLUG).join(SAVE_NAME);
    path.canonicalize().is_ok_and(|actual| actual == expected)
}

const VERSION: u32 = 35;
/// Envelope nativo; a sessão normal só poderá aceitar este marcador.
pub const NATIVE_VERSION: u32 = 45;
const HEADER_SIZE: usize = 12;
const CRC_SIZE: usize = 4;
const MIN_PLAN_SIZE: usize = 20;
const MAX_PLAN_SIZE: usize = 2 * 1024 * 1024;
const SAVE_NAME: &str = "mundo.dvxl";
const TEMP_NAME: &str = "mundo.dvxl.city.tmp";

#[derive(Debug)]
pub enum CityProfileError {
    Save(SaveError),
    Plan(CityPlanError),
    ProfileChanged,
}
impl std::fmt::Display for CityProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Save(error) => write!(f, "{error}"),
            Self::Plan(error) => write!(f, "plano da cidade inválido: {error:?}"),
            Self::ProfileChanged => write!(f, "o mundo não pertence a esta sessão da cidade"),
        }
    }
}
impl std::error::Error for CityProfileError {}
impl From<SaveError> for CityProfileError {
    fn from(value: SaveError) -> Self {
        Self::Save(value)
    }
}
impl From<CityPlanError> for CityProfileError {
    fn from(value: CityPlanError) -> Self {
        Self::Plan(value)
    }
}
impl From<io::Error> for CityProfileError {
    fn from(value: io::Error) -> Self {
        Self::Save(value.into())
    }
}

type Result<T> = std::result::Result<T, CityProfileError>;

/// Sessão opt-in. O plano é independente da dimensão ativa e da
/// disponibilidade do JAR depois da criação.
pub struct CityProfile {
    dir: PathBuf,
    base_seed: u64,
    plan: Arc<EndCityWorkerPlan>,
    encoded_plan: Box<[u8]>,
    version: u32,
}

impl CityProfile {
    /// Só cria em pasta que não existia. Se for um mundo legado, falha
    /// antes de gravar qualquer byte nele. A pasta pai deve existir.
    pub fn create_new(dir: &Path, initial_save: &[u8], plan: EndCityWorkerPlan) -> Result<Self> {
        let game = game_from_bytes(initial_save)?;
        let base_seed = game.base_seed;
        if !plan.matches_seed(Dimension::Final.seed_for(base_seed)) {
            return Err(CityPlanError::WrongSeed.into());
        }
        let encoded_plan = plan.to_persisted_bytes()?.into_boxed_slice();
        let bytes = envelope(initial_save, &encoded_plan);
        fs::create_dir(dir)?;
        let target = dir.join(SAVE_NAME);
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target);
        match file {
            Ok(mut file) => {
                if let Err(error) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
                    drop(file);
                    let _ = fs::remove_file(target);
                    let _ = fs::remove_dir(dir);
                    return Err(error.into());
                }
            }
            Err(error) => {
                let _ = fs::remove_dir(dir);
                return Err(error.into());
            }
        }
        Ok(Self {
            dir: dir.to_owned(),
            base_seed,
            plan: Arc::new(plan),
            encoded_plan,
            version: VERSION,
        })
    }

    /// A pasta do mundo já foi reservada pelo menu. Instala o arquivo
    /// completo sem substituir um destino que já exista, nem na corrida.
    pub fn initialize_native(
        dir: &Path,
        initial_save: &[u8],
        proof: VerifiedShipPlan,
    ) -> Result<Self> {
        let game = game_from_bytes(initial_save)?;
        let plan = proof.into_plan();
        let base_seed = game.base_seed;
        if game.dimension != Dimension::Overworld || !game.others.is_empty() {
            return Err(CityProfileError::ProfileChanged);
        }
        if !plan.matches_seed(Dimension::Final.seed_for(base_seed)) {
            return Err(CityPlanError::WrongSeed.into());
        }
        let encoded_plan = plan.to_persisted_bytes()?.into_boxed_slice();
        let valid = fs::symlink_metadata(dir)?.file_type().is_dir();
        if !valid {
            return Err(CityProfileError::ProfileChanged);
        }
        let dir = dir.canonicalize()?;
        let path = dir.join(SAVE_NAME);
        let temp = dir.join(TEMP_NAME);
        let mut file = OpenOptions::new().write(true).create_new(true).open(&temp)?;
        let bytes = envelope_for(NATIVE_VERSION, initial_save, &encoded_plan);
        let written = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        // Um rename pode substituir o arquivo existente. hard_link só
        // publica o save se o destino continuar livre.
        let installed = written.and_then(|_| fs::hard_link(&temp, &path));
        let _ = fs::remove_file(&temp);
        installed?;
        Ok(Self { dir, base_seed, plan: Arc::new(plan), encoded_plan, version: NATIVE_VERSION })
    }

    pub fn open(dir: &Path) -> Result<(Self, SaveGame)> {
        Self::open_version(dir, VERSION)
    }

    pub fn open_native(dir: &Path) -> Result<(Self, SaveGame)> {
        Self::open_version(dir, NATIVE_VERSION)
    }

    fn open_version(dir: &Path, version: u32) -> Result<(Self, SaveGame)> {
        let bytes = fs::read(dir.join(SAVE_NAME))?;
        let (inner, plan_bytes) = split_for(version, &bytes)?;
        let mut game = game_from_bytes(inner)?;
        let base_seed = game.base_seed;
        let plan = EndCityWorkerPlan::from_persisted_bytes(
            plan_bytes,
            Dimension::Final.seed_for(base_seed),
        )?;
        if version == NATIVE_VERSION && !plan.ship_rewards_only() {
            return Err(CityProfileError::ProfileChanged);
        }
        let session = Self {
            dir: dir.to_owned(),
            base_seed,
            plan: Arc::new(plan),
            encoded_plan: plan_bytes.into(),
            version,
        };
        if game.world.dimension == Dimension::Final {
            session.bind_end_world(&mut game.world)?;
            session.accept_resident_sentries(&game.world, &mut game.endgame);
        }
        for other in &mut game.others {
            if other.world.dimension == Dimension::Final {
                session.bind_end_world(&mut other.world)?;
                session.accept_resident_sentries(&other.world, &mut other.endgame);
            }
        }
        Ok((session, game))
    }

    pub fn accept_resident_sentries(
        &self,
        world: &crate::world::World,
        end: &mut crate::endgame::EndgameState,
    ) {
        for at in self.plan.sentry_chunks() {
            self.plan.install_sentries_on_arrival(at, world, end);
        }
    }

    /// A sessão chama após aceitar um chunk ou após uma chegada síncrona.
    pub fn accept_sentries(
        &self,
        at: crate::chunk::ChunkPos,
        world: &crate::world::World,
        end: &mut crate::endgame::EndgameState,
    ) -> usize {
        self.plan.install_sentries_on_arrival(at, world, end)
    }

    /// Liga o perfil à instância inicial do End, antes do primeiro chunk.
    pub fn bind_end_world(&self, world: &mut crate::world::World) -> Result<()> {
        if !world.bind_end_city_plan(self.plan()) {
            return Err(CityProfileError::ProfileChanged);
        }
        Ok(())
    }

    /// Pool vinculado ao mesmo plano e à vida da sessão opt-in. Não
    /// reutilizar resultados após abrir outro mundo, mesmo de seed igual.
    pub fn generation_pool(&self, workers: usize) -> crate::jobs::GenerationPool {
        crate::jobs::GenerationPool::with_end_city_preview(workers, self.plan())
    }

    pub fn matches_save_path(&self, path: &Path) -> bool {
        self.dir.canonicalize().ok().is_some_and(|dir| {
            path.canonicalize()
                .is_ok_and(|actual| actual == dir.join(SAVE_NAME))
        })
    }

    #[cfg(feature = "qa-end-native")]
    pub fn is_native(&self) -> bool { self.version == NATIVE_VERSION }

    pub fn plan(&self) -> Arc<EndCityWorkerPlan> {
        Arc::clone(&self.plan)
    }

    /// O pacote interior pode mudar de versão e de dimensão, mas não
    /// de mundo. Não substitui um destino corrompido ou com outro plano.
    pub fn save(&self, inner: &[u8]) -> Result<()> {
        if game_from_bytes(inner)?.base_seed != self.base_seed {
            return Err(CityProfileError::ProfileChanged);
        }
        let tmp = self.dir.join(TEMP_NAME);
        let path = self.dir.join(SAVE_NAME);
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        let result = (|| {
            let old = fs::read(&path)?;
            let (old_inner, old_plan) = split_for(self.version, &old)?;
            if old_plan != self.encoded_plan.as_ref()
                || game_from_bytes(old_inner)?.base_seed != self.base_seed
            {
                return Err(CityProfileError::ProfileChanged);
            }
            let bytes = envelope_for(self.version, inner, &self.encoded_plan);
            file.write_all(&bytes)?;
            file.sync_all()?;
            Ok(())
        })();
        drop(file);
        let result = result.and_then(|()| fs::rename(&tmp, path).map_err(Into::into));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

fn envelope(inner: &[u8], plan: &[u8]) -> Vec<u8> {
    envelope_for(VERSION, inner, plan)
}

fn envelope_for(version: u32, inner: &[u8], plan: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_SIZE + inner.len() + plan.len() + CRC_SIZE);
    out.extend_from_slice(MAGIC);
    out.extend(version.to_le_bytes());
    out.extend((plan.len() as u32).to_le_bytes());
    out.extend(plan);
    out.extend(inner);
    out.extend(crc32(&out).to_le_bytes());
    out
}

#[cfg(test)]
fn split(bytes: &[u8]) -> std::result::Result<(&[u8], &[u8]), SaveError> {
    split_for(VERSION, bytes)
}

fn split_for(version: u32, bytes: &[u8]) -> std::result::Result<(&[u8], &[u8]), SaveError> {
    match save_version_of(bytes) {
        None => return Err(SaveError::BadMagic),
        Some(actual) if actual == version => {}
        Some(other) => return Err(SaveError::UnsupportedVersion(other)),
    }
    let end = bytes
        .len()
        .checked_sub(CRC_SIZE)
        .filter(|&n| n >= HEADER_SIZE)
        .ok_or(SaveError::Truncated)?;
    let (body, crc) = bytes.split_at(end);
    if crc32(body).to_le_bytes().as_slice() != crc {
        return Err(SaveError::ChecksumMismatch);
    }
    let plan_size = u32::from_le_bytes(body[8..HEADER_SIZE].try_into().unwrap()) as usize;
    if !(MIN_PLAN_SIZE..=MAX_PLAN_SIZE).contains(&plan_size) {
        return Err(SaveError::CorruptChunk);
    }
    let (plan, inner) = body[HEADER_SIZE..]
        .split_at_checked(plan_size)
        .ok_or(SaveError::Truncated)?;
    Ok((inner, plan))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::PURPUR_BLOCK;
    use crate::chunk::ChunkPos;
    use crate::end_city_scene::{find_foundation, QaCity};
    use crate::math::{IVec3, Vec3};
    use crate::save::{
        game_to_bytes_with_discoveries, world_to_bytes, PlayerSave, SaveExtras, SAVE_VERSION,
        SAVE_VERSION_DISCOVERY,
    };
    use crate::survival::SurvivalState;
    use crate::vanilla_data::recipe_discovery::DiscoverySave;
    use crate::weather::Weather;
    use crate::world::World;
    use std::collections::{BTreeSet, HashMap};

    const SEED: u64 = 92;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new(name: &str) -> Self {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "techcraft-city-{name}-{}-{stamp}",
                std::process::id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn city_plan(base_seed: u64) -> EndCityWorkerPlan {
        let seed = Dimension::Final.seed_for(base_seed);
        let f = (0..8)
            .find_map(|i| find_foundation(seed, i, [2, 2]))
            .unwrap();
        let mut scene = QaCity::new(seed, f);
        scene.add_fixture_block(IVec3::new(-1, 200, -17), PURPUR_BLOCK);
        scene.chunk_index().worker_plan()
    }

    #[test]
    fn mundo_novo_so_gera_com_opt_in_e_reabre_entre_dimensoes_com_receitas() {
        let root = Fixture::new("reabre");
        let dir = root.0.join("new");
        let overworld = World::new_dimension(SEED, Dimension::Overworld);
        let initial = world_to_bytes(&overworld);
        assert_eq!(save_version_of(&initial), Some(SAVE_VERSION));
        let profile = CityProfile::create_new(&dir, &initial, city_plan(SEED)).unwrap();
        let save = dir.join(SAVE_NAME);
        let first = fs::read(&save).unwrap();
        assert_eq!(split(&first).unwrap().0, initial);
        assert!(matches!(
            game_from_bytes(&first),
            Err(SaveError::UnsupportedVersion(VERSION))
        ));
        assert!(matches!(
            super::super::save_world(&overworld, &save),
            Err(SaveError::UnsupportedVersion(VERSION))
        ));
        assert_eq!(fs::read(&save).unwrap(), first);
        let (reopened, game) = CityProfile::open(&dir).unwrap();
        assert_eq!(game.dimension, Dimension::Overworld);
        assert_eq!(game.recipe_discovery, DiscoverySave::default());
        assert_eq!(
            reopened
                .plan()
                .new_chunk(ChunkPos::new(-1, -2))
                .get(15, 200, 15),
            PURPUR_BLOCK
        );
        let end = World::new_dimension(SEED, Dimension::Final);
        let player = PlayerSave::new(
            Vec3::new(3., 120., 5.),
            0.,
            0.,
            Vec3::new(2., 123., 2.),
            SurvivalState::new(),
        );
        let (f, c, t, e, a) = (
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
        );
        let extras = SaveExtras {
            furnaces: &f,
            chests: &c,
            button_timers: &t,
            enchanting: &e,
            anvils: &a,
            tech: None,
            village: None,
            endgame: None,
            structures: None,
            brewing: None,
            wither: None,
            beacons: None,
        };
        let progress = DiscoverySave {
            known: BTreeSet::from(["minecraft:stick".into()]),
            ..Default::default()
        };
        let inner = game_to_bytes_with_discoveries(
            SEED,
            &end,
            &player,
            &extras,
            &[(&overworld, &extras)],
            &Weather::new(SEED),
            None,
            &progress,
        )
        .unwrap();
        assert_eq!(save_version_of(&inner), Some(SAVE_VERSION_DISCOVERY));
        profile.save(&inner).unwrap();
        let second = fs::read(&save).unwrap();
        assert_eq!(
            split(&second).unwrap(),
            (inner.as_slice(), split(&first).unwrap().1)
        );
        let (reopened, mut game) = CityProfile::open(&dir).unwrap();
        assert_eq!(game.dimension, Dimension::Final);
        assert_eq!(
            game.world
                .ensure_chunk(ChunkPos::new(-1, -2))
                .get(15, 200, 15),
            PURPUR_BLOCK
        );
        assert_eq!(game.others[0].world.dimension, Dimension::Overworld);
        assert_eq!(game.recipe_discovery, progress);
        assert_eq!(
            reopened.plan().to_persisted_bytes().unwrap(),
            split(&first).unwrap().1
        );
        assert!(reopened
            .save(&world_to_bytes(&World::new(SEED + 1)))
            .is_err());
        assert_eq!(fs::read(&save).unwrap(), second);
    }

    #[test]
    fn nao_adota_save_legado_e_nao_sobrescreve_perfil_corrompido() {
        let root = Fixture::new("protege");
        let legacy = root.0.join("old");
        fs::create_dir(&legacy).unwrap();
        let world = world_to_bytes(&World::new(SEED));
        fs::write(legacy.join(SAVE_NAME), &world).unwrap();
        assert!(CityProfile::create_new(&legacy, &world, city_plan(SEED)).is_err());
        assert!(CityProfile::open(&legacy).is_err());
        assert_eq!(fs::read(legacy.join(SAVE_NAME)).unwrap(), world);

        let new = root.0.join("new");
        let profile = CityProfile::create_new(&new, &world, city_plan(SEED)).unwrap();
        let path = new.join(SAVE_NAME);
        let mut bytes = fs::read(&path).unwrap();
        // CRC exterior íntegro, mas o plano foi trocado por um de outra seed.
        let other = city_plan(SEED + 1).to_persisted_bytes().unwrap();
        let changed = envelope(&world, &other);
        fs::write(&path, &changed).unwrap();
        assert!(matches!(
            CityProfile::open(&new),
            Err(CityProfileError::Plan(CityPlanError::WrongSeed))
        ));
        assert!(matches!(
            profile.save(&world),
            Err(CityProfileError::ProfileChanged)
        ));
        assert_eq!(fs::read(&path).unwrap(), changed);
        bytes[HEADER_SIZE + 1] ^= 1;
        fs::write(&path, &bytes).unwrap();
        assert!(matches!(
            CityProfile::open(&new),
            Err(CityProfileError::Save(SaveError::ChecksumMismatch))
        ));
        assert!(profile.save(&world).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert!(!new.join(TEMP_NAME).exists());
    }
}
