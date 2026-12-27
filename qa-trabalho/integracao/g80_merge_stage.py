"""Merge only fresh disposable stages into one combined QA directory."""
import shutil, sys
from pathlib import Path
out=Path(sys.argv[1]);assert not out.exists();out.mkdir(parents=False)
worlds=out/"mundos";worlds.mkdir()
for arg in sys.argv[2:]:
    stage=Path(arg);assert stage.is_dir() and not stage.is_symlink()
    for p in stage.iterdir():
        assert not p.is_symlink()
        if p.name=="mundos":
            for room in p.iterdir():
                assert room.is_dir() and not room.is_symlink()
                assert (room/"mundo.dvxl").is_file()
                target=worlds/room.name;assert not target.exists();shutil.copytree(room,target)
        else:
            assert p.is_file() and p.suffix.lower() not in (".jar",".zip",".exe",".ogg",".mp3")
            target=out/p.name
            if target.exists():assert target.read_bytes()==p.read_bytes()
            else:shutil.copy2(p,target)
for marker in ("spawn-egg-bancada.cfg","equine-egg-bancada.cfg"):
    assert (out/marker).is_file()
rooms=list(worlds.iterdir())
for marker in ("spawn-egg-cena.cfg","equine-egg-cena.cfg"):
    assert sum((p/marker).is_file() for p in rooms)==1
assert sum((p/"skeleton-trap-cena.cfg").is_file() for p in rooms)>=1
print(f"GENERAL80_COMBINED_STAGE_OK worlds={len(rooms)} independent_root_markers=2 real_trap_sheets=1 no_package=1")
