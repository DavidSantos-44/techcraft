//! Presentation-only capability for explicitly prepared disposable native rooms.
//! Never activates gameplay, creates a save, or changes launch-root binding.
use super::{Mob,MobKind,Path};
pub(super) const ROOT_MARKER:&str="approved-rigs-visual-root.txt";
pub(super) const ROOT_SIGN:&[u8]=b"TECHCRAFT APPROVED NATIVE VISUAL ROOT 1\n";
pub(super) const ROOM_MARKER:&str="approved-rigs-visual-room.txt";
pub(super) const FIXTURE_SIGN:&[u8]=b"TECHCRAFT APPROVED NATIVE VISUAL FIXTURE 1\n";
pub(super) const HUT_SIGN:&[u8]=b"TECHCRAFT APPROVED NATIVE VISUAL HUT 1\n";
pub(super) const FIXTURE_NAME:&str="QA modelos nativos 199 204";
pub(super) const HUT_NAME:&str="Cabana, trepadeiras e relogio";
fn regular(p:&Path,dir:bool)->bool{
    p.symlink_metadata().is_ok_and(|m|if dir{m.file_type().is_dir()}else{m.file_type().is_file()})
}
fn marker(p:&Path,wanted:&[u8])->bool{
    regular(p,false)&&p.metadata().is_ok_and(|m|m.len()==wanted.len() as u64)
        &&std::fs::read(p).ok().as_deref()==Some(wanted)
}
#[cfg(feature="qa-end-normal-world")]
pub(super) fn root_authenticated()->bool{
    crate::launch_root::ordinary_end_root().is_some_and(|r|
        regular(r,true)&&regular(&r.join("mundos"),true)&&marker(&r.join(ROOT_MARKER),ROOT_SIGN)
        &&regular(&r.join("atualizador.txt"),false)
        &&r.join("atualizador.txt").metadata().is_ok_and(|m|m.len()<=16)
        &&std::fs::read_to_string(r.join("atualizador.txt")).is_ok_and(|s|s.trim()=="off"))
}
#[cfg(not(feature="qa-end-normal-world"))]
pub(super) fn root_authenticated()->bool{false}
#[cfg(feature="qa-end-normal-world")]
pub(super) fn signed_room(path:&Path)->bool{
    if !root_authenticated()||!super::java_end_runtime::ordinary_path(path)||!regular(path,false){return false;}
    let Some(root)=crate::launch_root::ordinary_end_root()else{return false;};
    let Some(dir)=path.parent()else{return false;};
    let Some(slug)=dir.file_name().and_then(|s|s.to_str())else{return false;};
    let expected=if slug==crate::shell::sanitize_world_name(FIXTURE_NAME){FIXTURE_SIGN}
        else if slug==crate::shell::sanitize_world_name(HUT_NAME){HUT_SIGN}
        else{return false;};
    regular(dir,true)&&marker(&dir.join(ROOM_MARKER),expected)
        &&dir.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
}
#[cfg(not(feature="qa-end-normal-world"))]
pub(super) fn signed_room(_path:&Path)->bool{false}
pub(super) fn panda_art()->[Option<bool>;2]{
    if let Some(pack)=crate::texpack::global(){return pack.panda_art_status();}
    // Explicit user preference OFF confirms no art was selected; an
    // automatic lookup that returned None might have failed, so stays
    // unknown, never permission to replace the native route.
    no_pack_status(std::env::var("TEXTURAS_MINECRAFT").ok().as_deref())
}
pub(super) fn no_pack_status(setting:Option<&str>)->[Option<bool>;2]{
    // Empty/inherited whitespace is ambiguous even if the existing
    // general pack loader treats it as disabled. It is not A opt-in.
    if setting.is_some_and(|s|matches!(s.trim().to_ascii_lowercase().as_str(),"nenhum"|"off")){
        [Some(false);2]
    }else{[None;2]}
}
pub(super) fn panda_index(m:&Mob)->usize{
    debug_assert_eq!(m.kind,MobKind::Panda);
    usize::from(m.panda_personalidade()==crate::panda::Personalidade::Marrom)
}
