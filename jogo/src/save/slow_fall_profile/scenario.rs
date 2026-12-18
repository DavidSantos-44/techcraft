//! Disposable brewing fixture. It requires both a private QA directory
//! and the world signature checked by the byte-level envelope.
use super::{open, seal, stamp_room, Phase, SaveError, SaveGame, EXTRA_BYTES, MAX_INNER, SEED};
use crate::{
    alchemy::{brew_step, BrewingStandState},
    block::{BREWING_STAND, STONE},
    item::{
        ItemRegistry, ItemStack, ITEM_BLAZE_POWDER, ITEM_NETHER_WART, ITEM_PHANTOM_MEMBRANE,
        ITEM_WATER_BOTTLE,
    },
    math::{IVec3, Vec3},
    save::{game_to_bytes_extras, PlayerSave, SaveExtras},
    shell::WORLD_SAVE_FILE,
    survival::SurvivalState,
    world::World,
};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub const SLUG: &str = "qa-queda-lenta";
const STAND: IVec3 = IVec3::new(4, 202, 4);

fn denied() -> SaveError {
    std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "caminho fora da bancada de queda lenta",
    )
    .into()
}

fn worlds_dir(root: &Path) -> Result<PathBuf, SaveError> {
    if !root.is_absolute() {
        return Err(denied());
    }
    let expected = root.canonicalize()?.join("mundos");
    if fs::symlink_metadata(&expected)?.file_type().is_symlink()
        || expected.canonicalize()? != expected
        || !expected.is_dir()
    {
        return Err(denied());
    }
    Ok(expected)
}

fn checked_save(root: &Path, path: &Path) -> Result<PathBuf, SaveError> {
    let dir = worlds_dir(root)?.join(SLUG);
    let expected = dir.join(WORLD_SAVE_FILE);
    if path != expected && path != root.join("mundos").join(SLUG).join(WORLD_SAVE_FILE) {
        return Err(denied());
    }
    let meta = fs::symlink_metadata(&expected)?;
    if fs::symlink_metadata(&dir)?.file_type().is_symlink()
        || !meta.is_file()
        || expected.canonicalize()? != expected
        || meta.len() > (MAX_INNER + EXTRA_BYTES) as u64
    {
        return Err(denied());
    }
    Ok(expected)
}

/// Open read-only. Reject aliases, wrong slug, out-of-tree targets and
/// wrong-world bytes. The scenario does not modify a save supplied here.
pub fn open_room(root: &Path, path: &Path) -> Result<(SaveGame, Phase), SaveError> {
    let path = checked_save(root, path)?;
    let mut bytes = Vec::new();
    File::open(&path)?
        .take((MAX_INNER + EXTRA_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    open(&bytes)
}

fn encode(world: &World, player: &PlayerSave, stand: BrewingStandState) -> Vec<u8> {
    let brewing = HashMap::from([(STAND, stand)]);
    game_to_bytes_extras(
        world,
        Some(player),
        &SaveExtras {
            furnaces: &HashMap::new(),
            chests: &HashMap::new(),
            button_timers: &HashMap::new(),
            enchanting: &HashMap::new(),
            anvils: &HashMap::new(),
            tech: None,
            village: None,
            endgame: None,
            structures: None,
            brewing: Some(&brewing),
            wither: None,
            beacons: None,
        },
    )
}

fn fixture() -> Result<Vec<u8>, SaveError> {
    let mut world = World::new(SEED);
    for x in 1..=6 {
        for z in 1..=6 {
            world.set_block_quiet(IVec3::new(x, 201, z), STONE);
        }
    }
    // Leave the signature cells free; their support isn't part of the recipe.
    world.set_block_quiet(super::SIG[0], crate::block::AIR);
    if !stamp_room(&mut world) {
        return Err(SaveError::CorruptChunk);
    }
    world.set_block_quiet(STAND, BREWING_STAND);
    let feet = Vec3::new(4.5, 202., 2.5);
    let player = PlayerSave::new(feet, 0., 0., feet, SurvivalState::new());
    let mut stand = BrewingStandState::new();
    let items = ItemRegistry::new();
    let awkward = brew_step(ITEM_WATER_BOTTLE, ITEM_NETHER_WART).ok_or(SaveError::CorruptChunk)?;
    stand.bottles[0] = Some(ItemStack::new(&items, awkward, 1));
    stand.ingredient = Some(ItemStack::new(&items, ITEM_PHANTOM_MEMBRANE, 1));
    stand.fuel = Some(ItemStack::new(&items, ITEM_BLAZE_POWDER, 1));
    seal(&encode(&world, &player, stand), Phase::Ready)
}

/// Requires an existing worlds directory in the supplied QA root. Creates
/// exactly one fresh slot; never opens an existing world for writing.
pub fn create_room(root: &Path) -> Result<PathBuf, SaveError> {
    let data = fixture()?;
    let dir = worlds_dir(root)?.join(SLUG);
    fs::create_dir(&dir)?;
    let path = dir.join(WORLD_SAVE_FILE);
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)?
        .write_all(&data)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        alchemy::{BREWS_PER_BLAZE_POWDER, BREW_SECS},
        save::game_from_bytes,
        slow_fall::tick_qa_brew,
    };
    use std::sync::atomic::{AtomicU32, Ordering};

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static ID: AtomicU32 = AtomicU32::new(0);
            let tmp = std::env::temp_dir().canonicalize().unwrap();
            loop {
                let p = tmp.join(format!(
                    "techcraft-queda-lenta-{}-{}",
                    std::process::id(),
                    ID.fetch_add(1, Ordering::Relaxed)
                ));
                match fs::create_dir(&p) {
                    Ok(()) => {
                        fs::create_dir(p.join("mundos")).unwrap();
                        return Self(p);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => panic!("{e}"),
                }
            }
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn persist(path: &Path, game: &SaveGame, phase: Phase, stand: BrewingStandState) {
        let inner = encode(&game.world, game.player.as_ref().unwrap(), stand);
        fs::write(path, seal(&inner, phase).unwrap()).unwrap();
    }

    #[test]
    fn ciclo_real_salva_no_meio_prepara_bebe_e_nao_duplica() {
        let scratch = Scratch::new();
        let path = create_room(&scratch.0).unwrap();
        let initial = fs::read(&path).unwrap();
        let (start, mut phase) = open_room(&scratch.0, &path).unwrap();
        assert_eq!(phase, Phase::Ready);
        assert_eq!(start.world.get_block(STAND), BREWING_STAND);
        assert_eq!(seal(&initial, Phase::Ready).unwrap(), initial);
        assert!(create_room(&scratch.0).is_err());
        assert_eq!(fs::read(&path).unwrap(), initial);

        let mut stand = start.brewing[&STAND];
        assert!(!tick_qa_brew(&mut stand, &mut phase, BREW_SECS - 1.));
        persist(&path, &start, phase, stand);
        let (mid, mut phase) = open_room(&scratch.0, &path).unwrap();
        let mut stand = mid.brewing[&STAND];
        assert_eq!(stand.brew_remaining, 1.);
        assert_eq!(stand.brewing_ingredient, Some(ITEM_PHANTOM_MEMBRANE));
        assert_eq!(stand.fuel_charges, BREWS_PER_BLAZE_POWDER);
        assert!(tick_qa_brew(&mut stand, &mut phase, 1.));
        assert_eq!(phase, Phase::Brewed);
        assert_eq!(stand.bottles, [None; 3]);
        assert_eq!(stand.ingredient, None);
        assert_eq!(stand.fuel, None);
        assert_eq!(stand.fuel_charges, BREWS_PER_BLAZE_POWDER - 1);
        persist(&path, &mid, phase, stand);
        assert!(matches!(
            game_from_bytes(&fs::read(&path).unwrap()),
            Err(SaveError::UnsupportedVersion(super::super::VERSION))
        ));
        let (brewed, mut phase) = open_room(&scratch.0, &path).unwrap();
        assert_eq!(brewed.brewing[&STAND], stand);
        assert!(phase.take_qa_drink());
        persist(&path, &brewed, phase, stand);
        let (spent, mut phase) = open_room(&scratch.0, &path).unwrap();
        assert_eq!(phase, Phase::Spent);
        assert_eq!(spent.brewing[&STAND], stand);
        assert!(!phase.take_qa_drink());
        assert!(!tick_qa_brew(&mut stand, &mut phase, BREW_SECS));
    }

    #[test]
    fn copia_em_outro_caminho_e_save_sem_assinatura_sao_recusados() {
        let scratch = Scratch::new();
        let path = create_room(&scratch.0).unwrap();
        let copy = scratch.0.join(WORLD_SAVE_FILE);
        fs::copy(&path, &copy).unwrap();
        assert!(open_room(&scratch.0, &copy).is_err());
        let (mut game, _) = open_room(&scratch.0, &path).unwrap();
        game.world.set_block_quiet(super::super::SIG[0], STONE);
        fs::write(
            &path,
            encode(
                &game.world,
                game.player.as_ref().unwrap(),
                game.brewing[&STAND],
            ),
        )
        .unwrap();
        assert!(open_room(&scratch.0, &path).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn links_para_save_e_pasta_externos_sao_recusados() {
        use std::os::unix::fs::symlink;
        let a = Scratch::new();
        let b = Scratch::new();
        let external = create_room(&b.0).unwrap();
        let source = fs::read(&external).unwrap();
        let dir = a.0.join("mundos").join(SLUG);
        symlink(external.parent().unwrap(), &dir).unwrap();
        let path = dir.join(WORLD_SAVE_FILE);
        assert!(create_room(&a.0).is_err());
        assert!(open_room(&a.0, &path).is_err());
        fs::remove_file(&dir).unwrap();
        fs::create_dir(&dir).unwrap();
        symlink(&external, &path).unwrap();
        assert!(open_room(&a.0, &path).is_err());
        assert_eq!(fs::read(&external).unwrap(), source);
    }
}
