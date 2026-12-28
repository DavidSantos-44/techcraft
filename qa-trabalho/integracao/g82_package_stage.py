"""Author only fresh selected QA rows and exact isolated roots; never touch user saves.
Store-only template until exact supplemental gates and fresh feedback.
"""
import argparse,hashlib,json,os,re,shutil,stat,subprocess,time,zipfile
from pathlib import Path
SOURCE="5221573605ecaed7bea28852e49616f0ee2867bf"
COW_RUN=52242836063
COW_ID=18029468624
COW_HEAD="08dc3f222abc2ce61756e11d8684aa38b28d15ec"
COW_ARCHIVE_SHA="baf78455f676af0dac185c2be7f6d782af6d27394e66d4b8c499213254e551eb"
COW_EXE_SHA="175cc020e25857b90d4fe64d9bdc9c6345ff1f9bd71bff3962c5d24eab08623c"
COW_FILES={"techcraft-cow-qa.exe","atualizador.txt","qa-normal-cow-manifest.txt","Jogar-Vaca-QA.cmd","LEIA-TESTE.txt","mundos/qa-vaca-normal/mundo.dvxl","mundos/qa-vaca-normal/qa-normal-cow-room.txt","mundos/qa-vaca-normal/meta.cfg"}
# slug -> author stage, scene marker (None if ordinary), exact required root files
ROWS={
 "shulker-cor-e-concha":("shulker",None,()),
 "papagaio-domar-e-seguir":("pending","parrot-cena.cfg",("parrot-bancada.cfg",)),
 "papagaio-poleiros-e-festa":("pending","parrot-wander-cena.cfg",("parrot-wander-bancada.cfg",)),
 "cavalos-sela-e-equipamentos":("horse",None,("CAVALOS-NOVO-TESTE.txt",)),
 "ovos-de-geracao-animais":("pending","spawn-egg-cena.cfg",("spawn-egg-bancada.cfg","OVOS-COORDENADAS.txt","ESTACOES-NOVAS.txt")),
 "ovos-de-geracao-cavalo-esqueleto":("equine","equine-egg-cena.cfg",("equine-egg-bancada.cfg",)),
 "curral-crescimento-dos-filhotes":("livestock",None,("g80-livestock-fixture.cfg","CURRAL-NOVO-TESTE.txt")),
 "jaguatirica-confianca-e-fuga":("pending","ocelot-cena.cfg",("ocelot-bancada.cfg",)),
 "cavalo-esqueleto-tempestade-natural":("pending","skeleton-trap-cena.cfg",("skeleton-trap-bancada.cfg",)),
 "cavalo-esqueleto-armadilha-e-cavaleiros":("pending","skeleton-trap-cena.cfg",("skeleton-trap-bancada.cfg",)),
 "slimes-naturais":("pending","slime-natural-cena.cfg",("COORDENADAS.txt",)),
 "papagaio-geracao-natural":("pending","parrot-natural-cena.cfg",("parrot-natural-bancada.cfg","PAPAGAIO-NATURAL.txt")),
 "jaguatiricas-filhote-e-crescimento":("pending","ocelot-breed-cena.cfg",("ocelot-breed-bancada.cfg",)),
 "jaguatirica-geracao-natural":("pending","ocelot-natural-cena.cfg",("ocelot-natural-bancada.cfg","JAGUATIRICA-NATURAL.txt")),
}
TOP=tuple(ROWS)[:3]
PENDING_GUIDES={
 "cavalos-sela-e-equipamentos":"Cavalos - sela e equipamentos: no cavalo domesticado, sela direta ou Ctrl + botão direito. Shift + clique transfere item. Slot vazio não cria item; salve/reabra. Leia CAVALOS-NOVO-TESTE.txt.",
 "ovos-de-geracao-animais":"Ovos de geração - animais: clique no chão com os ovos diretos de papagaio, jaguatirica e creeper; não são ovos de gaiola/dispenser. Confira os dois geradores já preparados e micélio apenas se ainda pendentes. Para porco, ovelha, galinha, vaca e cabra: ovo no chão (adulto), mesmo ovo no adulto (filhote); alimente com cenoura, trigo ou sementes conforme espécie. Um alimento por uso em sobrevivência, sem consumo no criativo; crescimento antecipado, não instantâneo; cabra filhote sem chifre. Leia ESTACOES-NOVAS.txt e salve/reabra.",
 "ovos-de-geracao-cavalo-esqueleto":"Ovos de geração - cavalo-esqueleto: clique no topo de bloco inteiro, confirme corpo nativo e consumo único em sobrevivência; não é reprodução ou dispenser; salve/reabra.",
 "curral-crescimento-dos-filhotes":"Curral - crescimento dos filhotes: alimente os filhotes preparados e confira crescimento; vaca cogumelo marrom recebe flor e tigela. Leia CURRAL-NOVO-TESTE.txt.",
 "jaguatirica-confianca-e-fuga":"Jaguatirica - confiança e fuga: veja a jaguatirica nativa e use peixe para ganhar confiança; compare aproximação e fuga, salve/reabra.",
 "cavalo-esqueleto-tempestade-natural":"Cavalo esqueleto - tempestade natural: aguarde o evento previsto na bancada, observe geração e aproximação; não confunda com o mundo da armadilha já preparada.",
 "cavalo-esqueleto-armadilha-e-cavaleiros":"Cavalo esqueleto - armadilha e cavaleiros: aproxime-se do cavalo preparado. Confira cavaleiros montados, capacetes e arcos, sem duplicação.",
 "slimes-naturais":"Slimes naturais: siga COORDENADAS.txt, observe geração na bancada com condições naturais e os creepers; sem corpos pré-colocados.",
 "papagaio-geracao-natural":"Papagaio - geração natural: siga PAPAGAIO-NATURAL.txt. A bancada inicia sem papagaio e aguarda a geração nativa prevista; não é ovo direto.",
 "jaguatiricas-filhote-e-crescimento":"Jaguatiricas - filhote e crescimento: alimente os dois adultos preparados, veja o bebê e o crescimento; salve/reabra.",
 "jaguatirica-geracao-natural":"Jaguatirica - geração natural: siga JAGUATIRICA-NATURAL.txt. A bancada inicia sem jaguatirica e aguarda a geração nativa prevista."
}
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def plain(p):
    m=p.lstat()
    assert not p.is_symlink() and not getattr(m,"st_file_attributes",0)&0x400,p
    return p
def copy_file(src,dst):
    assert plain(src).is_file()
    if dst.exists():assert plain(dst).is_file() and sha(src)==sha(dst),dst
    else:shutil.copy2(src,dst)
def room(src,dst,marker):
    assert plain(src).is_dir() and not dst.exists()
    expected={"mundo.dvxl","meta.cfg"}|({marker} if marker else set())
    assert {p.name for p in src.iterdir()}==expected,(src,expected)
    dst.mkdir()
    for n in expected:copy_file(src/n,dst/n)
def write(p,data):
    with p.open("xb") as f:f.write(data)
def select_normal(out,selection,stages):
    selected=json.loads(selection.read_text(encoding="utf-8"))
    assert set(selected)=={"source","pending_g81","include_cow","feedback_confirmed"}
    assert selected["source"]==SOURCE and selected["feedback_confirmed"] is True
    pending=selected["pending_g81"]
    assert isinstance(pending,list) and len(set(pending))==len(pending) and set(pending)<=set(ROWS)-{TOP[0]}
    wanted=[slug for slug in ROWS if slug in set(pending)|set(TOP)]
    assert wanted[:3]==list(TOP) and 3<=len(wanted)<=14
    out.mkdir();worlds=out/"mundos";worlds.mkdir()
    for slug in wanted:
        owner,marker,files=ROWS[slug]
        stage=plain(stages/owner);room(stage/"mundos"/slug,worlds/slug,marker)
        for name in files:copy_file(stage/name,out/name)
    # Existing marker is ordering-only; preserve native authorship when any G78 rows retained.
    if any(ROWS[slug][0]=="pending" for slug in wanted):copy_file(stages/"pending"/"feedback77-bancada.cfg",out/"feedback77-bancada.cfg")
    write(out/"general82-pacote.cfg",b"TECHCRAFT GENERAL82 FOCUS PACKAGE 1\n")
    write(out/"atualizador.txt",b"off")
    print(f"G82_SELECTED_NORMAL_STAGE_OK worlds={len(wanted)} no_old_entries=1 pristine_shk1=1")
    return wanted,bool(selected["include_cow"])
def stage_t(out,bat,mite,exe,recovery,source):
    package=out/"Morcego-T";package.mkdir();root=package/"qa-end-nativo";root.mkdir();(root/"mundos").mkdir()
    copy_file(exe,package/"techcraft-morcego-t.exe");copy_file(recovery,package/"recovery-identity.exe")
    for owner,slug,mark in [(bat,"qa-morcego-nativo","qa-bat-world.txt"),(mite,"qa-endermite-nativo","qa-endermite-world.txt")]:
        room(owner/"mundos"/slug,root/"mundos"/slug,mark)
    copy_file(bat/"qa-bat-root.txt",root/"qa-bat-root.txt");copy_file(mite/"qa-endermite-root.txt",root/"qa-endermite-root.txt")
    now=int(time.time());os.utime(root/"mundos"/"qa-endermite-nativo"/"mundo.dvxl",(now-20,now-20));os.utime(root/"mundos"/"qa-morcego-nativo"/"mundo.dvxl",(now,now))
    a=sha(package/"techcraft-morcego-t.exe");b=sha(package/"recovery-identity.exe");assert a!=b
    manifest={"tipo":"previa-geral-46","fonte":source,"sha256":a,"sha256_recovery":b,"qa_focus_only":True,"qa_bat_native":True,"qa_endermite_native":True,"qa_focus_llama":False,"atualizador":"off","mundos":3}
    write(package/"previa-manifesto.json",json.dumps(manifest,ensure_ascii=False).encode())
    write(root/"techcraft-geral-root.txt",f"TECHCRAFT GERAL ROOT 1\nmode=T\ntipo=previa-geral-46\nsource={source}\nexe_sha256={a}\nrelative=qa-end-nativo".encode())
    write(root/"atualizador.txt",b"off")
    print("G82_T_LEGACY_AUTH_SCOPE_STAGE_OK exact_two_native_rooms=1 distinct_recovery_identity=1 no_assets=1")
    return {"source":source,"exe_sha256":a,"recovery_sha256":b,"manifest_sha256":sha(package/"previa-manifesto.json"),"worlds":["qa-morcego-nativo","qa-endermite-nativo"]}
def download_cow(archive):
    # Exact same-repository Actions artifact. CI token read-only, no external game data.
    endpoint=f"repos/DavidSantos-44/techcraft/actions/artifacts/{COW_ID}"
    meta=json.loads(subprocess.check_output(["gh","api",endpoint],encoding="utf-8"))
    assert meta["id"]==COW_ID and meta["name"]=="techcraft-cow-qa-disposable-private" and not meta["expired"]
    assert meta["workflow_run"]["id"]==COW_RUN and meta["workflow_run"]["head_sha"]==COW_HEAD
    assert meta["digest"]=="sha256:"+COW_ARCHIVE_SHA and meta["size_in_bytes"]==12199729
    with archive.open("xb") as f:subprocess.check_call(["gh","api",endpoint+"/zip"],stdout=f)
    assert sha(archive)==COW_ARCHIVE_SHA and archive.stat().st_size==12199729
def stage_cow(out,archive):
    assert sha(archive)==COW_ARCHIVE_SHA
    root=out/"Vaca-QA";root.mkdir()
    with zipfile.ZipFile(archive) as z:
        infos=z.infolist();names=[f.filename for f in infos if not f.is_dir()]
        assert len(names)==len(set(names)) and set(names)==COW_FILES,names
        for f in infos:
            assert not stat.S_ISLNK(f.external_attr>>16)
            if f.is_dir():assert f.filename in {"mundos/","mundos/qa-vaca-normal/"};continue
            dst=root/f.filename;dst.parent.mkdir(parents=True,exist_ok=True)
            write(dst,z.read(f))
    exe=root/"techcraft-cow-qa.exe";assert sha(exe)==COW_EXE_SHA
    manifest=root/"qa-normal-cow-manifest.txt"
    expected=f"TECHCRAFT NORMAL COW FIXTURE MANIFEST 1\nexe=techcraft-cow-qa.exe\nsha256={COW_EXE_SHA}\nroom=qa-vaca-normal\nseed=197\ninstance=1fd9f6423ac779f299734fb11d46cab5\nupdater=off\n".encode()
    assert manifest.read_bytes()==expected
    assert (root/"atualizador.txt").read_text(encoding="ascii").strip()=="off"
    print("G82_COW_OPAQUE_SUBROOT_OK eight_files=1 exact_exe_manifest=1 one_initial_pending_room=1")
    return {"source":COW_HEAD,"run":COW_RUN,"artifact":COW_ID,"artifact_sha256":COW_ARCHIVE_SHA,"exe_sha256":COW_EXE_SHA,"manifest_sha256":sha(manifest),"worlds":["qa-vaca-normal"]}
def inventory(root):
    files={}
    for p in root.rglob("*"):
        plain(p)
        if p.is_file():
            rel=p.relative_to(root).as_posix()
            assert not re.search(r"(?i)(textures\.zip$|\.jar$|\.ogg$|\.mp3$|\.wav$|\.flac$|\.m4a$|\.png$|\.webm$|jogo\.log$|qa-.*-proof\.txt$|process-copy\.txt$)",rel),rel
            files[rel]=sha(p)
    return files
def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("out",type=Path);ap.add_argument("stages",type=Path);ap.add_argument("selection",type=Path)
    ap.add_argument("normal_exe",type=Path);ap.add_argument("t_exe",type=Path);ap.add_argument("recovery_exe",type=Path);ap.add_argument("launchers",type=Path)
    ap.add_argument("--cow-archive",type=Path)
    a=ap.parse_args();source=os.environ["GITHUB_SHA"];assert len(source)==40 and all(c in "0123456789abcdef" for c in source)
    wanted,has_cow=select_normal(a.out,a.selection,a.stages)
    copy_file(a.normal_exe,a.out/"TechCraft.exe")
    t=stage_t(a.out,a.stages/"bat",a.stages/"endermite",a.t_exe,a.recovery_exe,source)
    for name in ("Jogar-Geral.cmd","Jogar-Morcego.cmd"):copy_file(a.launchers/name,a.out/name)
    copy_file(a.launchers/"Jogar-Morcego.ps1",a.out/"Morcego-T"/"Jogar-Morcego.ps1")
    cow=None
    if has_cow:
        assert a.cow_archive is not None
        download_cow(a.cow_archive);cow=stage_cow(a.out,a.cow_archive)
        copy_file(a.launchers/"Jogar-Vaca-QA.cmd",a.out/"Jogar-Vaca-QA.cmd")
    guide=(a.launchers/"LEIA-TESTE.txt").read_text(encoding="utf-8")
    if has_cow:guide+="\n4. Jogar-Vaca-QA.cmd: bancada privada, apenas um ovo de vaca. Clique direito no chao, confira uma vaca e consumo do unico ovo; salve/reabra uma vez. Nao e a liberacao dos ovos em mundos comuns.\n"
    remaining=[slug for slug in wanted if slug not in TOP]
    if remaining:guide+="\nPendências anteriores (somente estas; pule o que já tiver aprovado):\n"+"\n".join("- "+PENDING_GUIDES[x] for x in remaining)+"\n"
    write(a.out/"LEIA-TESTE.txt",guide.encode("utf-8"))
    manifest={"tipo":"previa-geral-82","fonte":source,"production_source":SOURCE,"technical_gates":[52241810755,52241810822,52241810860,52241810828,52247891702,52247470012],"normal_exe_sha256":sha(a.out/"TechCraft.exe"),"normal_worlds":wanted,"t_scope":t,"cow_scope":cow,"atualizador":"off","files":inventory(a.out)}
    write(a.out/"versao-geral82.json",json.dumps(manifest,ensure_ascii=False,indent=2).encode())
    print("G82_STAGE_PROVENANCE_OK exact_file_hashes=1 source_production=1 separate_T=1 cow="+str(int(has_cow)))
if __name__=="__main__":main()
