"""Actual signed T fishing proof. Only disposable fixtures; never user saves."""
from pathlib import Path
import argparse
import json
import os
import shutil
import subprocess
import tempfile
from feather_runtime_room_process import check_manifest, run, sha, write


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--exe", type=Path, required=True)
    p.add_argument("--stage-exe", type=Path, required=True)
    p.add_argument("--rod-stage-exe", type=Path, required=True)
    p.add_argument("--source", required=True)
    args = p.parse_args()
    assert len(args.source) == 40 and all(c in "0123456789abcdef" for c in args.source)
    exe_source = args.exe.resolve(strict=True)
    stage_source = args.stage_exe.resolve(strict=True)
    rod_source = args.rod_stage_exe.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="tc-native-rod-") as td:
        folder = Path(td).resolve()
        package = folder / "package"
        package.mkdir()
        exe = package / ("jogo-qa.exe" if os.name == "nt" else "jogo-qa")
        shutil.copy2(exe_source, exe)
        exe_sha = sha(exe)
        root = package / "qa-end-nativo"
        (root / "mundos").mkdir(parents=True)
        manifest = {"tipo": "previa-geral-32", "fonte": args.source,
                    "sha256": "0" * 64, "sha256_qa": exe_sha,
                    "qa_feather_room": True, "qa_rod_room": True, "qa_rod_extended_loot": True}
        write(package / "previa-manifesto.json", json.dumps(manifest))
        write(root / "techcraft-geral-root.txt",
              f"TECHCRAFT GERAL ROOT 1\nmode=T\ntipo=previa-geral-32\nsource={args.source}\nexe_sha256={exe_sha}\nrelative=qa-end-nativo")
        write(root / "atualizador.txt", "off\n")
        write(root / "qa-astra-root.txt", "TECHCRAFT QA ASTRA ROOT 1\n")
        write(root / "qa-end-procedural.txt", "TECHCRAFT QA END PROCEDURAL 1\n")
        write(root / "qa-pearl-root.txt", "TECHCRAFT QA PEARL ROOT 1\n")
        for slug in ("qa-camara-da-patina", "qa-cidade-do-silencio", "qa-end-procedural", "qa-pearl-clock", "qa-mansao-nativa"):
            scene = root / "mundos" / slug
            scene.mkdir()
            write(scene / "meta.cfg", "synthetic launch identity only\n")
            write(scene / "mundo.dvxl", "synthetic launch identity only\n")
        write(root / "mundos/qa-pearl-clock/qa-pearl-world.txt", "TECHCRAFT QA PEARL ROOM 1\n")
        jar = package / "synthetic-launch-identity.jar"
        write(jar, "identity only; no assets")
        for is_rod, preparer in ((False, stage_source), (True, rod_source)):
            stage = folder / ("rod-stage" if is_rod else "feather-stage")
            output = subprocess.run([str(preparer), str(stage)], check=True, capture_output=True, text=True, timeout=180)
            print(output.stdout, end="")
            inventory = check_manifest(stage, is_rod)
            for row in inventory["files"]:
                dst = root / row["path"]
                dst.parent.mkdir(parents=True, exist_ok=True)
                assert not dst.exists()
                shutil.copy2(stage / row["path"], dst)
            man_name = "qa-rod-copy-manifest.json" if is_rod else "qa-feather-copy-manifest.json"
            shutil.copy2(stage / man_name, root / man_name)
            assert check_manifest(root, is_rod) == inventory
        save = root / "mundos/qa-rod-fishing/mundo.dvxl"
        before = sha(save)
        run(exe, root, jar, "--techcraft-qa-rod-probe", t=False, ok=False)
        assert sha(save) == before
        marker = root / "mundos/qa-rod-fishing/qa-rod-room.txt"
        original = marker.read_bytes()
        marker.write_bytes(b"invalid marker")
        failed = run(exe, root, jar, "--techcraft-qa-rod-probe", ok=False)
        assert "TECHCRAFT_LAUNCH_ROOT_REFUSED Marker" in failed
        assert sha(save) == before
        marker.write_bytes(original)
        manifest_path = package / "previa-manifesto.json"
        original_manifest = manifest_path.read_bytes()
        reduced = dict(manifest)
        del reduced["qa_rod_room"], reduced["qa_rod_extended_loot"]
        manifest_path.write_text(json.dumps(reduced), encoding="utf-8")
        run(exe, root, jar, "--techcraft-qa-rod-probe", ok=False)
        assert sha(save) == before
        manifest_path.write_bytes(original_manifest)
        output = run(exe, root, jar, "--techcraft-qa-rod-probe")
        assert "ROD_RUNTIME_PROCESS_OK" in output and "ROD_TREASURE_APP_OK" in output
        assert "MENDING_NATIVE_ROD_ACQUISITION_APP_OK" in output
        assert sha(save) != before
        assert check_manifest(root, False) == check_manifest(folder / "feather-stage", False)
        assert check_manifest(folder / "rod-stage", True) == inventory
        print("MENDING_NATIVE_ROD_PROCESS_OK signed_T=1 legacy_control=1 no_ordinary_activation=1 source_fixture_unchanged=1")


if __name__ == "__main__":
    main()
