"""Actual non-test App proof in fresh disposable roots. Never touches player saves."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def main():
    exe, stage = (Path(arg).resolve(strict=True) for arg in sys.argv[1:3])
    source = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    assert len(source) == 40
    with tempfile.TemporaryDirectory(prefix="tc-grindstone-g38-process-") as tmp:
        package = Path(tmp).resolve()
        copy = package / exe.name
        shutil.copy2(exe, copy)
        digest = hashlib.sha256(copy.read_bytes()).hexdigest()
        manifest = package / "previa-manifesto.json"
        base = {"tipo": "previa-geral-38", "fonte": source, "sha256": digest}
        manifest.write_text(json.dumps({**base, "qa_grindstone_room": True}), encoding="utf-8")
        # Identity exists only for the existing launcher; no client data.
        jar = package / "identity-only.jar"
        jar.write_bytes(b"dummy identity path")
        root = package / "qa-end-nativo"
        subprocess.check_call([str(stage), str(root)])
        neighbors = []
        for slug in ("qa-camara-da-patina", "qa-cidade-do-silencio", "qa-end-procedural"):
            room = root / "mundos" / slug
            room.mkdir()
            for name in ("meta.cfg", "mundo.dvxl"):
                p = room / name
                p.write_bytes(b"neighbor identity only")
                neighbors.append(p)
        (root / "qa-astra-root.txt").write_bytes(b"TECHCRAFT QA ASTRA ROOT 1\n")
        (root / "qa-end-procedural.txt").write_bytes(b"TECHCRAFT QA END PROCEDURAL 1\n")
        (root / "atualizador.txt").write_bytes(b"off\n")
        def marker(mode, relative):
            return f"TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo=previa-geral-38\nsource={source}\nexe_sha256={digest}\nrelative={relative}".encode()
        (root / "techcraft-geral-root.txt").write_bytes(marker("T", "qa-end-nativo"))
        clean = {k: v for k, v in os.environ.items() if not k.startswith("TECHCRAFT_")}
        env = {**clean, "TECHCRAFT_GERAL_LAUNCH_MODE": "T", "TECHCRAFT_GERAL_LAUNCH_ROOT": str(root),
               "TECHCRAFT_UPDATE_URL": "off", "TECHCRAFT_JAVA_REF": str(jar),
               "TECHCRAFT_QA_END_NATIVO_ROOT": str(root), "TECHCRAFT_QA_PHANTOM_ROOT": str(root),
               "TECHCRAFT_QA_PHANTOM_TIMING": "1", "TECHCRAFT_QA_PHANTOM_NATURAL": "1", "TECHCRAFT_QA_ICONES": "1",
               "TEXTURAS_MINECRAFT":"off","DADOS_MINECRAFT":"off"}
        path = root / "mundos/qa-rebolo/mundo.dvxl"
        initial = path.read_bytes()
        probe = root / "qa-grindstone-process-proof.txt"
        def run(expected, env=env, cwd=root):
            result = subprocess.run([str(copy), "--techcraft-qa-grindstone-probe"], env=env, cwd=cwd, capture_output=True, text=True, timeout=120)
            print(result.stdout, result.stderr, sep="\n")
            assert (result.returncode == 0) == expected, result.returncode
            return result.stdout + result.stderr
        assert "Dedicated disposable" in run(False)
        assert path.read_bytes() == initial
        probe.write_bytes(b"TECHCRAFT GRINDSTONE DISPOSABLE PROCESS PROOF 1\n")
        manifest.write_text(json.dumps(base), encoding="utf-8")
        assert "exact T required" in run(False)
        assert path.read_bytes() == initial
        manifest.write_text(json.dumps({**base, "qa_grindstone_room": True}), encoding="utf-8")
        room_marker = root / "mundos/qa-rebolo/qa-grindstone-world.txt"
        old = room_marker.read_bytes()
        room_marker.write_bytes(old.replace(b"93031", b"93030"))
        assert "TECHCRAFT_LAUNCH_ROOT_REFUSED" in run(False)
        room_marker.write_bytes(old)
        assert path.read_bytes() == initial
        nr = package / "mundo-livre"
        (nr / "mundos").mkdir(parents=True)
        (nr / "atualizador.txt").write_bytes(b"off\n")
        (nr / "techcraft-geral-root.txt").write_bytes(marker("N", "mundo-livre"))
        (nr / probe.name).write_bytes(probe.read_bytes())
        nenv = {**clean, "TECHCRAFT_GERAL_LAUNCH_MODE": "N", "TECHCRAFT_GERAL_LAUNCH_ROOT": str(nr),
                "TECHCRAFT_UPDATE_URL": "off", "TECHCRAFT_JAVA_REF": str(jar),
                "TECHCRAFT_END_NAVIO_NOVOS_MUNDOS": "1", "TECHCRAFT_END_NAVIO_EXIGIR": "1"}
        assert "exact T required" in run(False, env=nenv, cwd=nr)
        assert "exact T required" in run(False, env=clean, cwd=package)
        assert "GRINDSTONE_RUNTIME_PROCESS_OK" in run(True)
        assert path.read_bytes() != initial
        assert "Fresh initial fixture required" in run(False)
        assert all(p.read_bytes() == b"neighbor identity only" for p in neighbors)
        print("GRINDSTONE_G38_PROCESS_GATE_OK real_exe=1 capability_off=1 normal_off=1 standalone_off=1 wrong_seed=1 no_probe_marker=1 repeat_refused=1 unchanged_neighbors=6")

if __name__ == "__main__":
    main()
