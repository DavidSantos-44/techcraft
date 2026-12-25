"""Actual read-only CLI with synthetic non-art PNG bytes, no user assets."""
import argparse, hashlib, os, shutil, struct, subprocess, tempfile, warnings, zipfile, zlib
from pathlib import Path
PREFIX="assets/minecraft/textures/entity/"
LAYOUT={
 "bat":("bat.png",(32,32)),
 "endermite":("endermite.png",(64,32)),
 "ocelot":("cat/ocelot.png",(64,32)),
 **{f"parrot_{v}":(f"parrot/parrot_{v}.png",(32,32)) for v in ("red_blue","blue","green","yellow_blue","grey")},
}
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def chunk(tag,body):
    return struct.pack(">I",len(body))+tag+body+struct.pack(">I",zlib.crc32(tag+body)&0xffffffff)
def fixture_png(w,h,alpha=255):
    # Script-generated test pattern, intentionally not a game texture.
    row=bytes([23,91,137,alpha])*w
    return b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",w,h,8,6,0,0,0))+chunk(b"IDAT",zlib.compress((b"\0"+row)*h))+chunk(b"IEND",b"")
def main():
    ap=argparse.ArgumentParser();ap.add_argument("--exe",type=Path,required=True);ap.add_argument("--off-exe",type=Path);a=ap.parse_args()
    with tempfile.TemporaryDirectory(prefix="tc-fauna-local-proof-") as tmp:
        root=Path(tmp).resolve();cwd=root/"no-writes";cwd.mkdir()
        full=[(PREFIX+path,fixture_png(*dims)) for path,dims in LAYOUT.values()]
        def archive(name,rows,method=zipfile.ZIP_DEFLATED):
            p=root/name
            with warnings.catch_warnings():
                warnings.simplefilter("ignore",UserWarning)
                with zipfile.ZipFile(p,"w",compression=method) as z:
                    for key,raw in rows:z.writestr(key,raw)
            return p
        def run(source,code,expected,exe=a.exe):
            clean={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_")}
            # Even inherited malicious-looking launch hints cannot cause
            # normal startup, binding, config or world writes.
            clean["TECHCRAFT_GERAL_LAUNCH_MODE"]="N"
            clean["TECHCRAFT_GERAL_LAUNCH_ROOT"]=str(root/"missing-world")
            before={p:digest(p) for p in ([source] if source.is_file() else source.rglob("*")) if p.is_file() and not p.is_symlink()}
            x=subprocess.run([str(exe.resolve(strict=True)),"--techcraft-small-fauna-catalog-check",str(source)],cwd=cwd,env=clean,capture_output=True,text=True,encoding="utf8",errors="replace",timeout=45)
            print(x.stdout,x.stderr,flush=True);assert x.returncode==code,(x.returncode,code,x.stdout,x.stderr)
            for value in expected:assert value in x.stdout+x.stderr,value
            assert not list(cwd.iterdir()) and not (root/"missing-world").exists()
            assert all(digest(p)==sha for p,sha in before.items())
        good=archive("local-original-shape-fixture.jar",full)
        sha=hashlib.sha256(full[0][1]).hexdigest()
        run(good,0,[f"key=bat status=sheet-compatible",f"sha256={sha} dims=32x32","compatible=8 model_verified=0 asset_origin_verified=0 writes=0"])
        stored=archive("stored.zip",full,zipfile.ZIP_STORED)
        run(stored,0,["compatible=8"])
        run(archive("missing.zip",full[1:]),2,["key=bat status=missing","compatible=7"])
        run(archive("duplicate.zip",full+[full[0]]),2,["key=bat status=duplicate","compatible=7"])
        run(archive("alias-only.zip",[("./"+full[0][0],full[0][1])]+full[1:]),2,["key=bat status=alias-only","compatible=7"])
        run(archive("canonical-shadow.zip",full+[("./"+full[0][0],full[0][1])]),2,["key=bat status=duplicate"])
        run(archive("wrong-shape.zip",[(full[0][0],fixture_png(16,16))]+full[1:]),2,["key=bat status=layout-unverified","dims=16x16"])
        run(archive("transparent.zip",[(full[0][0],fixture_png(32,32,0))]+full[1:]),2,["key=bat status=transparent","opaque=0 alpha=0"])
        wrong=bytearray(full[0][1]);wrong[-1]^=1
        run(archive("bad-png-crc.zip",[(full[0][0],bytes(wrong))]+full[1:]),2,["key=bat status=malformed","compatible=7"])
        run(archive("oversize.zip",[(full[0][0],b"x"*(256*1024+1))]+full[1:]),2,["key=bat status=too-large"])
        inconsistent=root/"mismatched-local-header.zip";bad=bytearray(stored.read_bytes())
        offset=bad.index(full[0][0].encode());bad[offset+len(full[0][0])-1]=ord("x");inconsistent.write_bytes(bad)
        run(inconsistent,2,["key=bat status=malformed"])
        folder=root/"explicit-folder";folder.mkdir()
        for name,raw in full:
            q=folder/name;q.parent.mkdir(parents=True,exist_ok=True);q.write_bytes(raw)
        run(folder,0,["compatible=8"])
        escaped=root/"elsewhere.png";escaped.write_bytes(full[0][1]);bat=folder/full[0][0];bat.unlink()
        try:
            bat.symlink_to(escaped)
        except (OSError,NotImplementedError):
            print("FAUNA_LOCAL_SYMLINK_TEST_UNAVAILABLE")
        else:
            run(folder,2,["key=bat status=unsafe-path","compatible=7"])
        if a.off_exe:
            run(good,1,["FAUNA_LOCAL_CATALOG_REFUSED recurso desabilitado"],a.off_exe)
        print("FAUNA_LOCAL_PROCESS_GATE_OK canonical8=1 stored=1 deflated=1 missing=1 duplicate=2 alias=1 wrong_shape=1 transparent=1 png_crc=1 overcap=1 local_header=1 folder=1 no_writes=1 no_assets_distributed=1")
if __name__=="__main__":main()
