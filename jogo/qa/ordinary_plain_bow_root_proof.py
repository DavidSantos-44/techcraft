"""Read-only negative preflight tests on disposable copies, not user files."""
import hashlib, os, pathlib, shutil, subprocess, sys
root = pathlib.Path(sys.argv[1]).resolve()
work = pathlib.Path(sys.argv[2]).resolve()
exe_name = "techcraft-plain-bow-qa.exe" if os.name == "nt" else "techcraft-plain-bow-qa"
arg = "--techcraft-qa-ordinary-plain-bow-room"
save_rel = pathlib.Path("mundos/qa-arco-comum/mundo.dvxl")
def sha(path): return hashlib.sha256(path.read_bytes()).hexdigest()
pristine = sha(root / save_rel)
def refuse(room, args, cwd=None):
    before = sha(room / save_rel)
    out = subprocess.run([str(room/exe_name), *args], cwd=cwd or room, text=True, errors="replace", stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=45)
    assert out.returncode != 0 and "ORDINARY_PLAIN_BOW_ROOT_REFUSED" in out.stdout, out.stdout
    assert not (room/"jogo.log").exists() and sha(room/save_rel)==before
def copy(label):
    dest = work/label/root.name
    shutil.copytree(root,dest)
    return dest
refuse(root, [])
refuse(root, ["--not-a-bow-room"])
refuse(root, [arg], root.parent)
r=copy("manifest"); (r/"qa-ordinary-plain-bow-manifest.txt").write_text("bad\n");refuse(r,[arg])
r=copy("marker"); (r/"mundos/qa-arco-comum/ordinary-plain-bow-cena.cfg").write_text("bad\n");refuse(r,[arg])
r=copy("foreign_world"); extra=r/"mundos/foreign";extra.mkdir();shutil.copyfile(r/save_rel,extra/"mundo.dvxl");refuse(r,[arg])
r=copy("wrong_name");wrong=r.with_name("wrong-room");r.rename(wrong);refuse(wrong,[arg])
r=copy("stripped");shutil.copyfile(pathlib.Path(sys.argv[3])/"zero.inner",r/save_rel);refuse(r,[arg])
assert sha(root/save_rel)==pristine and not (root/"jogo.log").exists()
copy("app");copy("gui")
print("ORDINARY_PLAIN_BOW_ROOT_NEGATIVES_OK refused=8 no_log=8 no_save_mutation=8 two_pristine_copies=2")
