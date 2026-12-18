//! Identidade da bancada descartável do phantom. Um mundo comum não
//! é opt-in pela seed: exige caminho canônico e assinatura de blocos.
use crate::block::{AIR, BEDROCK, OBSIDIAN};
use crate::dimension::Dimension;
use crate::math::{IVec3, Vec3};
use crate::world::World;
use std::path::Path;

pub const ROOT_ENV: &str = "TECHCRAFT_QA_PHANTOM_ROOT";
pub const SLUG: &str = "qa-phantom";
pub const NAME: &str = "QA Phantom";
pub const SEED: u64 = 0x71_c4_110;
pub const FLOOR_Y: i32 = 208;
pub const MARK: IVec3 = IVec3::new(4, FLOOR_Y - 3, 4);
const SIGNATURE: [IVec3; 2] = [IVec3::new(3, FLOOR_Y - 3, 4), IVec3::new(4, FLOOR_Y - 3, 3)];
pub const PLAYER_FEET: Vec3 = Vec3::new(8.5, FLOOR_Y as f32 + 1., 12.5);
pub const FLY_START: Vec3 = Vec3::new(13.3, FLOOR_Y as f32 + 7.4, 12.5);

pub fn is_arena_save(path: &Path, root: &Path) -> bool {
    scoped_path(path, root, || std::env::current_dir().ok())
}

fn scoped_path(path: &Path, root: &Path, cwd: impl FnOnce() -> Option<std::path::PathBuf>) -> bool {
    if !root.is_absolute()
        || path.file_name().and_then(|v| v.to_str()) != Some(crate::shell::WORLD_SAVE_FILE)
        || path
            .parent()
            .and_then(Path::file_name)
            .and_then(|v| v.to_str())
            != Some(SLUG)
    {
        return false;
    }
    let Ok(canonical_root) = root.canonicalize() else {
        return false;
    };
    let suffix = Path::new("mundos")
        .join(SLUG)
        .join(crate::shell::WORLD_SAVE_FILE);
    let expected = canonical_root.join(&suffix);
    let absolute = if path.is_absolute() {
        if path != root.join(&suffix) && path != expected {
            return false;
        }
        path.to_owned()
    } else {
        // A lista de mundos do jogo devolve caminhos relativos. Só
        // aceite o sufixo exato e quando o processo estiver na raiz QA.
        if path != suffix {
            return false;
        }
        let Some(cwd) = cwd().and_then(|dir| dir.canonicalize().ok()) else {
            return false;
        };
        if cwd != canonical_root {
            return false;
        }
        cwd.join(path)
    };
    absolute.canonicalize().is_ok_and(|real| real == expected)
}

/// Preflight do launcher: usa o mesmo decodificador limitado do renderer.
pub fn check_java_sheet(path: &Path) -> Result<(), String> {
    crate::texpack::load_local_phantom_sheet(path).map(|_| ())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaState {
    Ready,
    Spent,
}

pub fn arena_state(world: &World) -> Option<ArenaState> {
    if world.dimension != Dimension::Overworld
        || world.seed != Dimension::Overworld.seed_for(SEED)
        || !world.is_resident(MARK)
        || !SIGNATURE
            .into_iter()
            .all(|p| world.get_block(p) == OBSIDIAN)
    {
        return None;
    }
    match world.get_block(MARK) {
        BEDROCK => Some(ArenaState::Ready),
        AIR => Some(ArenaState::Spent),
        _ => None,
    }
}

/// Criador do save descartável usa a mesma assinatura que o leitor.
pub fn stamp_signature(world: &mut World) -> bool {
    if world.dimension != Dimension::Overworld
        || world.seed != Dimension::Overworld.seed_for(SEED)
        || !world.is_resident(MARK)
        || !SIGNATURE
            .into_iter()
            .chain([MARK])
            .all(|p| world.get_block(p).is_air())
    {
        return false;
    }
    for p in SIGNATURE {
        world.set_block_quiet(p, OBSIDIAN);
    }
    world.set_block_quiet(MARK, BEDROCK);
    true
}

pub(crate) fn spend(world: &mut World) -> bool {
    if arena_state(world) != Some(ArenaState::Ready) {
        return false;
    }
    // Marca consumida no mesmo mundo e tick que a recompensa.
    // O escritor grava ambos na transação normal do save.
    world.set_block(MARK, AIR);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caminho_exato_e_resolucao_canonica() {
        let root =
            std::env::temp_dir().join(format!("techcraft-phantom-scope-{}", std::process::id()));
        let target = root
            .join("mundos")
            .join(SLUG)
            .join(crate::shell::WORLD_SAVE_FILE);
        let other = root
            .join("outro")
            .join(SLUG)
            .join(crate::shell::WORLD_SAVE_FILE);
        for p in [&target, &other] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, []).unwrap();
        }
        assert!(is_arena_save(&target, &root));
        assert!(!is_arena_save(&other, &root));
        let rel = Path::new("mundos")
            .join(SLUG)
            .join(crate::shell::WORLD_SAVE_FILE);
        assert!(scoped_path(&rel, &root, || Some(root.clone())));
        assert!(!scoped_path(&rel, &root, || Some(root.join("outro"))));
        #[cfg(unix)]
        {
            std::fs::remove_file(&target).unwrap();
            std::os::unix::fs::symlink(&other, &target).unwrap();
            assert!(!is_arena_save(&target, &root));
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
