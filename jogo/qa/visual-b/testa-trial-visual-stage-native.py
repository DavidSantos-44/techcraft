"""Cross-platform isolated stage producer proof; no launcher/package changes."""
import hashlib
import pathlib
import subprocess
import sys
exe, path = map(pathlib.Path, sys.argv[1:])
root=path.resolve()/'qa-end-nativo'
assert not root.exists()
(root/'mundos').mkdir(parents=True)
(root/'atualizador.txt').write_bytes(b'off\n')
(root/'techcraft-geral-root.txt').write_bytes(b'TECHCRAFT GERAL ROOT 1\nmode=T\n')
p=subprocess.run([str(exe.resolve()),str(root)],check=True,text=True,capture_output=True)
print(p.stdout,end='')
assert 'TRIAL_VISUAL_RUNTIME_STAGE_OK' in p.stdout
files={
 'atualizador.txt','techcraft-geral-root.txt','qa-omen-visual14-root.txt',
 'mundos/qa-agouro-visual-14/meta.cfg','mundos/qa-agouro-visual-14/mundo.dvxl',
 'mundos/qa-agouro-visual-14/qa-omen-visual14-world.txt'}
assert {str(f.relative_to(root)).replace('\\','/') for f in root.rglob('*') if f.is_file()}==files
assert (root/'qa-omen-visual14-root.txt').read_bytes()==b'TECHCRAFT QA OMEN VISUAL14 ROOT 1\n'
assert (root/'mundos/qa-agouro-visual-14/qa-omen-visual14-world.txt').read_bytes()==b'TECHCRAFT QA OMEN VISUAL14 WORLD 1\n'
before={f:hashlib.sha256((root/f).read_bytes()).hexdigest() for f in files}
assert subprocess.run([str(exe.resolve()),str(root)],capture_output=True).returncode!=0
assert before=={f:hashlib.sha256((root/f).read_bytes()).hexdigest() for f in files}
print('TRIAL_VISUAL_NATIVE_STAGE_OK files=6 signed_markers=2 duplicate_refused=1 source_unchanged=1')
