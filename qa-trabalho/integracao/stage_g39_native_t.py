"""Stage six real native QA worlds in a NEW package-owned T root.

No binaries, Java assets, user worlds, process proof markers or ZIPs are
copied. The caller builds and supplies the six native preparer executables
from the exact package source and incorporates the returned capabilities
into its own manifest, with the actual executable SHA and version.
"""
import argparse, json, os, shutil, subprocess, tempfile
from pathlib import Path
from golem_grindstone_g38_process import files, put, real, sha, stage_rooms

PRIOR = (
    ("astra_camaras", "qa-camara-da-patina", (), "Camara reaberta"),
    ("astra_cidade", "qa-cidade-do-silencio", (), "CIDADE_OK"),
    ("dot_qa_native_end_procedural", "qa-end-procedural",
     ("qa-end-procedural.txt",), "NATIVE_END_PREPARED_SAVE_OK"),
)
STAGE_TOOLS = ("dot_qa_golem_creation", "dot_qa_golem_repair", "qa_grindstone_scene")


def stage_native_t(package, examples):
    package, examples = Path(package), Path(examples)
    real(package); real(examples)
    package, examples = package.resolve(strict=True), examples.resolve(strict=True)
    root = package / "qa-end-nativo"
    if root.exists() or root.is_symlink():
        raise RuntimeError("T root already exists; never overwrite a world")
    ext = ".exe" if os.name == "nt" else ""
    def tool(name):
        path = examples / (name + ext)
        real(path)
        if not path.is_file(): raise RuntimeError(f"Missing native preparer {name}")
        return path.resolve(strict=True)
    tools = {name: tool(name) for name in tuple(row[0] for row in PRIOR) + STAGE_TOOLS}
    # Temporary root and all stage outputs are siblings of the final root,
    # within the caller-owned package. Only move a fully verified root.
    with tempfile.TemporaryDirectory(prefix="tc-g39-native-stage-", dir=package) as tmp:
        work = Path(tmp)
        new = work / "qa-end-nativo"
        (new / "mundos").mkdir(parents=True)
        put(new / "atualizador.txt", "off\n")
        put(new / "qa-astra-root.txt", "TECHCRAFT QA ASTRA ROOT 1\n")
        prior = {"qa-astra-root.txt": sha(new / "qa-astra-root.txt")}
        for name, slug, markers, witness in PRIOR:
            source = work / name
            result = subprocess.run([str(tools[name]), str(source)], cwd=work,
                                    check=True, timeout=240, stdout=subprocess.PIPE,
                                    stderr=subprocess.STDOUT, text=True, encoding="utf8",
                                    errors="replace")
            print(result.stdout, flush=True)
            if witness not in result.stdout:
                raise RuntimeError(f"Missing native stage witness {name}")
            wanted = (f"mundos/{slug}/meta.cfg", f"mundos/{slug}/mundo.dvxl") + markers
            if files(source) != set(wanted):
                raise RuntimeError(f"Unexpected files in {name}")
            for p in wanted:
                raw = (source / p).read_bytes()
                if not raw or (p.endswith(".dvxl") and raw[:4] != b"DVXL"):
                    raise RuntimeError(f"Invalid native save {p}")
                put(new / p, raw)
                prior[p] = sha(new / p)
                if sha(source / p) != prior[p]: raise RuntimeError(f"Stage digest mismatch {p}")
        if (new / "qa-end-procedural.txt").read_bytes() != b"TECHCRAFT QA END PROCEDURAL 1\n":
            raise RuntimeError("Native End marker mismatch")
        put(new / "astra-manifest.sha256", "".join(f"{prior[p]}  {p}\n" for p in sorted(prior)))
        caps = stage_rooms(new, *(tools[n] for n in STAGE_TOOLS))
        worlds = {p.name for p in (new / "mundos").iterdir() if p.is_dir()}
        expected = {row[1] for row in PRIOR} | {"qa-reparo-golem", "qa-criacao-golem", "qa-rebolo"}
        if worlds != expected:
            raise RuntimeError("Unexpected staged world")
        for world in worlds:
            if (new / "mundos" / world / "mundo.dvxl").read_bytes()[:4] != b"DVXL":
                raise RuntimeError(f"Invalid native save {world}")
        if not all(sha(new / p) == digest for p, digest in prior.items()):
            raise RuntimeError("Prior stage was altered")
        if root.exists() or root.is_symlink(): raise RuntimeError("T root collision")
        new.rename(root)
    print(f"G39_NATIVE_T_STAGE_OK worlds={len(worlds)} real_prior=3 native_rooms=3 updater_off=1 no_probe_markers=1", flush=True)
    return caps


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--package", type=Path, required=True)
    ap.add_argument("--examples", type=Path, required=True)
    args = ap.parse_args()
    print(json.dumps(stage_native_t(args.package, args.examples), sort_keys=True), flush=True)
