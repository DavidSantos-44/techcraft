"""Proof on a disposable physical copy. Never runs on the eventual user's world."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

FILES = (
    "qa-wolf-repair-root.txt",
    "mundos/qa-reparo-armadura-lobo/meta.cfg",
    "mundos/qa-reparo-armadura-lobo/mundo.dvxl",
    "mundos/qa-reparo-armadura-lobo/qa-wolf-repair-world.txt",
)
MARKER = "WOLF_CARE_PROCESS_OK T=1 hp10_26_28_40=1 armor46_54_62_64=1 creative_food_retained=1 creative_repair_debit2=1 fish_refused=1 standing_repair_refused=1 full_refused=2 native_v88=1 menu_reopens=3 marker_refused=1 metadata=1"

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(data, encoding="utf-8", newline="\n")

def snapshot(root):
    rows = [p for p in root.rglob("*") if p.is_file()]
    assert {p.relative_to(root).as_posix() for p in rows} == set(FILES)
    assert all(not p.is_symlink() and p.stat().st_size > 0 for p in rows)
    return {p.relative_to(root).as_posix(): sha(p) for p in rows}

def launch(exe, root, jar, *, t=True, ok=True):
    env = {k: v for k, v in os.environ.items() if not k.startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off", TEXTURAS_MINECRAFT="off", DADOS_MINECRAFT="off", JOGO_SEM_PAUSA="1")
    if t:
        env.update(TECHCRAFT_GERAL_LAUNCH_MODE="T", TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),
                   TECHCRAFT_QA_END_NATIVO_ROOT=str(root), TECHCRAFT_QA_PHANTOM_ROOT=str(root),
                   TECHCRAFT_QA_PHANTOM_TIMING="1", TECHCRAFT_QA_PHANTOM_NATURAL="1",
                   TECHCRAFT_QA_ICONES="1", TECHCRAFT_JAVA_REF=str(jar))
    p = subprocess.run([str(exe), "--techcraft-qa-wolf-care-probe"], cwd=root, env=env,
                       capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=180)
    print(p.stdout, end="")
    print(p.stderr, end="")
    assert (p.returncode == 0) == ok, f"unexpected exit {p.returncode}"
    return p.stdout + p.stderr

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True, type=Path)
    ap.add_argument("--stage-exe", required=True, type=Path)
    ap.add_argument("--source", required=True)
    ap.add_argument("--rod-scope", action="store_true")
    ap.add_argument("--snowball-scope", action="store_true")
    ap.add_argument("--g32-extended", action="store_true")
    args = ap.parse_args()
    assert len(args.source) == 40 and all(c in "0123456789abcdef" for c in args.source)
    source_exe, prep = args.exe.resolve(strict=True), args.stage_exe.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="tc-wolf-care-") as tmp:
        base = Path(tmp).resolve()
        stage = base / "stage"
        p = subprocess.run([str(prep), str(stage)], check=True, capture_output=True, text=True,
                           encoding="utf-8", errors="replace", timeout=180)
        print(p.stdout, end="")
        assert "WOLF_CARE_STAGE_OK seed=910124 native_v88=1 health10=1 armor46=1 food2_1=1 scutes4=1 files=4 new_room=1" in p.stdout
        original = snapshot(stage)
        again = subprocess.run([str(prep), str(stage)], capture_output=True, timeout=180)
        assert again.returncode != 0 and snapshot(stage) == original
        package = base / "package"
        package.mkdir()
        exe = package / ("TechCraft-QA.exe" if os.name == "nt" else "TechCraft-QA")
        shutil.copy2(source_exe, exe)
        root = package / "qa-end-nativo"
        root.mkdir()
        for rel in FILES:
            dst = root / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(stage / rel, dst)
            assert sha(dst) == original[rel]
        # Other proved G31 capabilities are selector-only fixture entries,
        # never opened or written by this single-room real process test.
        slugs = ("qa-camara-da-patina", "qa-cidade-do-silencio", "qa-end-procedural",
                     "qa-pearl-clock", "qa-mansao-nativa", "qa-reparo-golem",
                     "qa-agouro-compartilhado", "qa-feather-falling")
        if args.rod_scope: slugs += ("qa-rod-fishing",)
        if args.snowball_scope: slugs += ("qa-bola-de-neve",)
        for slug in slugs:
            d = root / "mundos" / slug
            write(d / "meta.cfg", "selector fixture only\n")
            write(d / "mundo.dvxl", "selector fixture only\n")
        write(root / "mundos/qa-feather-falling/LEIA-TESTE.txt", "selector fixture only\n")
        markers = {
            "qa-astra-root.txt": "TECHCRAFT QA ASTRA ROOT 1\n",
            "qa-end-procedural.txt": "TECHCRAFT QA END PROCEDURAL 1\n",
            "qa-pearl-root.txt": "TECHCRAFT QA PEARL ROOT 1\n",
            "mundos/qa-pearl-clock/qa-pearl-world.txt": "TECHCRAFT QA PEARL ROOM 1\n",
            "qa-golem-repair-root.txt": "TECHCRAFT QA GOLEM REPAIR ROOT 1\n",
            "mundos/qa-reparo-golem/qa-golem-repair-world.txt": "TECHCRAFT QA GOLEM REPAIR WORLD 1\n",
            "qa-omen-app-root.txt": "TECHCRAFT QA OMEN APP ROOT 1\n",
            "mundos/qa-agouro-compartilhado/qa-omen-app-world.txt": "TECHCRAFT QA OMEN APP WORLD 1\n",
            "qa-feather-root.txt": "TECHCRAFT QA FEATHER ROOT 1\n",
            "mundos/qa-feather-falling/qa-feather-room.txt": "TECHCRAFT QA FEATHER ROOM 1\nseed=291211\n",
        }
        if args.rod_scope:
            markers["qa-rod-root.txt"]="TECHCRAFT QA ROD ROOT 1\n"
            markers["mundos/qa-rod-fishing/qa-rod-room.txt"]="TECHCRAFT QA ROD ROOM 1\nseed=291212\n"
            write(root / "mundos/qa-rod-fishing/LEIA-TESTE.txt","selector fixture only\n")
        if args.snowball_scope:
            markers["qa-snowball-root.txt"]="TECHCRAFT QA SNOWBALL ROOT 1\n"
            markers["mundos/qa-bola-de-neve/qa-snowball-world.txt"]="TECHCRAFT QA SNOWBALL ROOM 1\n"
        for rel, data in markers.items():
            write(root / rel, data)
        manifest = package / "previa-manifesto.json"
        kind = "previa-geral-32" if args.g32_extended else "previa-geral-31"
        ident = {"tipo": kind, "fonte": args.source, "sha256": "0"*64,
                 "sha256_qa": sha(exe), "qa_golem_repair": True, "qa_omen_app": True,
                 "qa_feather_room": True, "qa_wolf_care": True}
        if args.rod_scope: ident["qa_rod_room"]=True
        if args.snowball_scope: ident["qa_snowball_room"]=True
        if args.g32_extended:
            assert args.rod_scope and args.snowball_scope
            ident.update(qa_rod_extended_loot=True,qa_wolf_absorption=True)
        write(manifest, json.dumps(ident))
        write(root / "techcraft-geral-root.txt",
              f"TECHCRAFT GERAL ROOT 1\nmode=T\ntipo={kind}\nsource={args.source}\nexe_sha256={sha(exe)}\nrelative=qa-end-nativo")
        write(root / "atualizador.txt", "off\n")
        jar = package / "fixture.jar"
        write(jar, "selector path only; no assets")
        save = root / FILES[2]
        assert sha(save) == original[FILES[2]]
        launch(exe, root, jar, t=False, ok=False)
        data = dict(ident)
        del data["qa_wolf_care"]
        data.pop("qa_wolf_absorption",None)
        write(manifest, json.dumps(data))
        assert "TECHCRAFT_LAUNCH_ROOT_REFUSED Flags" in launch(exe, root, jar, ok=False)
        write(manifest, json.dumps(dict(ident, tipo="previa-geral-30")))
        assert "TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest" in launch(exe, root, jar, ok=False)
        write(manifest, json.dumps(ident))
        if args.g32_extended:
            for cap in ("qa_wolf_absorption","qa_rod_extended_loot"):
                data=dict(ident);del data[cap];write(manifest,json.dumps(data))
                assert "TECHCRAFT_LAUNCH_ROOT_REFUSED Flags" in launch(exe,root,jar,ok=False)
                assert sha(save)==original[FILES[2]]
            write(manifest,json.dumps(ident))
            print("GERAL32_WOLF_NEW_CAP_NEGATIVES_OK absent2=1 no_save=1")
        marker = root / FILES[3]
        old_marker = marker.read_bytes()
        write(marker, "wrong marker")
        assert "TECHCRAFT_LAUNCH_ROOT_REFUSED Marker" in launch(exe, root, jar, ok=False)
        marker.write_bytes(old_marker)
        assert sha(save) == original[FILES[2]]
        assert MARKER in launch(exe, root, jar)
        assert sha(save) != original[FILES[2]]
        assert snapshot(stage) == original and marker.read_bytes() == old_marker
        assert all((root / rel).read_text(encoding="utf-8") == data for rel, data in markers.items())
        print(f"WOLF_CARE_COPY_OK files=4 source_unchanged=1 prepare_repeat_refused=1 normal_refused=1 generic_T_refused=1 old_version_refused=1 wrong_marker_refused=1 prior_markers={len(markers)} probe_copy=1")
if __name__ == "__main__":
    main()
