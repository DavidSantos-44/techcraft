"""Source-only G38 QA. All jar metadata and opaque bytes are synthetic.
No actual music or sound is fetched, generated, copied or played."""
import argparse,hashlib,json,os,subprocess,tempfile,zipfile
from pathlib import Path

def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def put(path,b):path.parent.mkdir(parents=True,exist_ok=True);path.write_bytes(b)
def json_bytes(obj):return json.dumps(obj,ensure_ascii=True,separators=(",",":")).encode()
def create_install(root):
    jar=root/"versions"/"1.21.8"/"1.21.8.jar"
    jar.parent.mkdir(parents=True,exist_ok=True)
    with zipfile.ZipFile(jar,"w",compression=zipfile.ZIP_DEFLATED) as z:
        for disc,event in [("cat",{"sound_id":"minecraft:music_disc.cat","range":64.0}),("13","minecraft:music_disc.13")]:
            z.writestr(f"data/minecraft/jukebox_song/{disc}.json",json_bytes({"description":"Synthetic QA","sound_event":event,"length_in_seconds":2.5,"comparator_output":7}))
    objects={}
    for disc in ["cat","13"]:
        raw=f"NOT AUDIO: opaque fixture {disc}".encode();digest=hashlib.sha1(raw).hexdigest()
        put(root/"assets"/"objects"/digest[:2]/digest,raw)
        objects[f"minecraft/sounds/records/{disc}.ogg"]={"hash":digest,"size":len(raw)}
    put(root/"assets"/"indexes"/"26.json",json_bytes({"objects":objects}))
    return jar

def run(exe,dir,env,args,marker):
    proc=subprocess.run([str(exe),*args],cwd=dir,env=env,text=True,encoding="utf-8",errors="replace",stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=180)
    print(proc.stdout,flush=True)
    assert proc.returncode==0 and marker in proc.stdout,(proc.returncode,proc.stdout)

def main():
    p=argparse.ArgumentParser();p.add_argument("--exe",required=True,type=Path);a=p.parse_args()
    exe=a.exe.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="tc-jukebox-source-") as tmp:
        base=Path(tmp).resolve();install=base/"actual-install";jar=create_install(install)
        profile=base/"profile";profile.mkdir()
        empty=base/"empty";empty.mkdir()
        env={k:v for k,v in os.environ.items() if not (k.startswith("TECHCRAFT_") or k in {"DADOS_MINECRAFT","SONS_MINECRAFT","TEXTURAS_MINECRAFT","APPDATA","HOME","USERPROFILE","MINECRAFT_HOME"})}
        env.update(APPDATA=str(empty),HOME=str(empty),USERPROFILE=str(profile),TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1")
        original={f:sha(f) for f in install.rglob("*") if f.is_file()}
        for case in ("root","pin","previous"):
            package=base/("package-"+case);package.mkdir()
            put(package/"qa-jukebox-source-only.txt",b"TECHCRAFT QA JUKEBOX SOURCE PROBE 1\n")
            texture=package/"textures.zip"
            with zipfile.ZipFile(texture,"w") as z:z.writestr("textures-only.txt","Synthetic unrelated texture package, no song metadata")
            e=env|dict(TEXTURAS_MINECRAFT=str(texture),MINECRAFT_HOME=str(install if case=="root" else empty))
            if case=="pin":e["TECHCRAFT_JAVA_REF"]=str(jar)
            if case=="previous":
                old=profile/"Downloads"/"techcraft-bancada-texturas-ab-java-local-02ac257-sourceqa"/"Resultados"/"referencia-java.json"
                put(old,json_bytes({"path":str(jar),"sha256":sha(jar)}))
            before=sha(texture)
            run(exe,package,e,[str(package)],"JUKEBOX_LOCAL_1218_APP_OK")
            assert sha(texture)==before
            assert all(sha(f)==h for f,h in original.items())
        put(old,json_bytes({"path":str(jar),"sha256":"0"*64}))
        run(exe,base,env|dict(MINECRAFT_HOME=str(empty)),["--missing"],"JUKEBOX_LOCAL_TAMPERED_PIN_REFUSED")
        run(exe,base,env|dict(DADOS_MINECRAFT="off",SONS_MINECRAFT="off",MINECRAFT_HOME=str(install),TECHCRAFT_JAVA_REF=str(jar)),["--off"],"JUKEBOX_LOCAL_OFF_OK")
        print("JUKEBOX_LOCAL_DISCOVERY_MATRIX_OK cases=3 explicit_root=1 explicit_pin=1 prior_hash_pin=1 tampered_pin_refused=1 original_files_unchanged=1 explicit_off=2 opaque_only=1")
if __name__=="__main__":main()
