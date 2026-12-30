"""Exact R5 Windows integration continuation. No player/runtime/asset output."""
import argparse,hashlib,json,os,re,subprocess,tomllib,zipfile
from pathlib import Path

HERE=Path(__file__).resolve().parent
M=json.loads((HERE/"c1_r5_windows_continuation_manifest.json").read_text(encoding="utf-8"))
EXPECTED=M["expected_targets"]
OLD={x["name"]:x["status"] for x in M["completed_off"]}
KNOWN={"pass","compiler_inherited","runtime_inherited"}
ANSI=re.compile(r"\x1b\[[0-9;]*m")
assert len(EXPECTED)==len(set(EXPECTED))==232 and EXPECTED==sorted(EXPECTED)
assert len(OLD)==203 and set(OLD)<=set(EXPECTED)
assert set(M["shards"])=={"off-tail","on-1","on-2","on-3"}
assert M["shards"]["off-tail"]["targets"]==[x for x in EXPECTED if x not in OLD]
assert len(M["shards"]["off-tail"]["targets"])==29 and M["partial_off"] in M["shards"]["off-tail"]["targets"]
assert [x for s in ("on-1","on-2","on-3") for x in M["shards"][s]["targets"]]==EXPECTED
assert all(x in KNOWN for x in OLD.values())

def sha(b):return hashlib.sha256(b).hexdigest()
def git(root,*args):
    return subprocess.check_output(["git","-C",str(root),*args]).decode("utf-8",errors="strict").strip()
def flags(mode,prior=False):
    assert mode in ("off","on")
    return M["features"]+("" if mode=="off" else ",visual-approved-native-fallback"+("" if prior else ",visual-approved-native-rigs"))
def closure(names,features):
    out=set()
    def add(n):
        if n in out:return
        out.add(n)
        for x in features.get(n,[]):
            if x in features:add(x)
    for n in names.split(","):
        assert n in features,n
        add(n)
    return out
def metadata(root,fl):
    features=tomllib.loads((root/"Cargo.toml").read_text(encoding="utf-8"))["features"]
    data=json.loads(subprocess.check_output(["cargo","metadata","--locked","--no-deps","--format-version=1"],cwd=root).decode("utf-8",errors="strict"))
    targets=next(p for p in data["packages"] if p["name"]=="jogo-voxel-david")["targets"]
    tests={t["name"]:set(t.get("required-features",[])) for t in targets if "test" in t["kind"]}
    available=sorted(n for n,r in tests.items() if r.issubset(closure(fl,features)))
    assert available==EXPECTED and sorted(tests)==EXPECTED,(str(root),set(EXPECTED)-set(available),set(available)-set(EXPECTED))
def lines(b):
    # Decode the entire log; no truncation or replacement. Only ANSI and
    # CRLF are removed globally, then runtime-only timing/PID/location.
    return ANSI.sub("",b.decode("utf-8",errors="strict")).splitlines()
def good(b):
    l=lines(b)
    terminal=[x for x in l if x.startswith("test result:")]
    return len(terminal)==1 and terminal[0].startswith("test result: ok.") and not any(x.startswith("error: test failed") or x.startswith("error: could not compile") for x in l)
def signature(b,name):
    l=lines(b)
    final_errors=[i for i,x in enumerate(l) if re.match(r'^error: could not compile .+ due to \d+ previous error',x)]
    if final_errors:
        errors=[i for i,x in enumerate(l) if re.match(r"^error(?:\[E\d+\])?:",x)]
        if len(final_errors)!=1 or not errors or errors[-1]!=final_errors[0] or len(errors)<2:return None
        first,last=errors[0],errors[-1]
        # Only a complete rustc test diagnostic, not a download, linker,
        # timeout or environment failure. Exact body through summary.
        final=l[last]
        if not re.fullmatch(r'error: could not compile .+ \(test "'+re.escape(name)+r'"\) due to \d+ previous errors?(?:; \d+ warnings? emitted)?',final):return None
        if not any(re.search(r"--> tests[\\/]",x) for x in l[first:last]):return None
        return ("compiler",tuple(l[first:last+1]))
    # Cargo's final test-failed/rerun line is NOT a compiler diagnostic.
    rerun=[x for x in l if x.startswith("error: test failed, to rerun pass")]
    if rerun!=[f"error: test failed, to rerun pass \x60--test {name}\x60"]:return None
    if any(re.match(r"^error(?:\[E\d+\])?:",x) and x not in rerun for x in l):return None
    panics=[]
    for i,x in enumerate(l):
        p=re.fullmatch(r"thread '(.+)' \(\d+\) panicked at (.+):",x)
        if not p:continue
        k=i+1
        while k<len(l) and not l[k].startswith("note: run with") and l[k]!="FAILED":k+=1
        if k==len(l):return None
        panics.append((p.group(1),p.group(2).replace(chr(92),"/"),tuple(l[i+1:k])))
    totals=[re.sub(r"; finished in .*$","",x) for x in l if x.startswith("test result: FAILED.")]
    if len(totals)!=1 or not panics:return None
    sets=[]
    for i,x in enumerate(l):
        if x=="failures:":
            k=i+1
            while k<len(l) and not l[k].startswith("test result:"):k+=1
            names=sorted(y.strip() for y in l[i+1:k] if y.strip())
            if "failures:" not in names:sets.append(names)
    if len(sets)!=1 or sorted(p[0] for p in panics)!=sets[0]:return None
    failure_count=re.search(r"; (\d+) failed;",totals[0])
    if not failure_count or int(failure_count.group(1))!=len(panics):return None
    return ("runtime",tuple(sorted(panics)),tuple(sets[0]),totals[0],tuple(rerun))
def classify(cur,old,rc,prc,name):
    if rc==0:return "pass" if old is None and prc is None and good(cur) else "unproven"
    if not prc or old is None:return "unproven"
    a=signature(cur,name);b=signature(old,name)
    if a is None or a!=b:return "unproven"
    return a[0]+"_inherited"
def execute(root,targets,fl,name,path):
    env=dict(os.environ,CARGO_TARGET_DIR=str(targets),CARGO_TERM_COLOR="never")
    # Exactly R5 stage12 invocation, isolated path-origin target caches.
    with path.open("xb") as out:
        code=subprocess.run(["cargo","test","--locked","--features",fl,"--test",name,"--","--test-threads=1","--nocapture"],cwd=root,env=env,stdout=out,stderr=subprocess.STDOUT).returncode
    return code,path.read_bytes()
def shard(which,current,previous,work,out):
    spec=M["shards"][which];mode=spec["mode"]
    assert git(current,"rev-parse","HEAD")==M["candidate"] and git(previous,"rev-parse","HEAD")==M["prior"]
    assert git(current,"status","--porcelain")=="" and git(previous,"status","--porcelain")==""
    for m in ("off","on"):
        metadata(current,flags(m));metadata(previous,flags(m,True))
    work.mkdir();out.mkdir()
    target_current=work/"tcur";target_prior=work/"tprior"
    assert target_current!=target_prior
    receipts=out/"receipts.jsonl";counts={}
    with receipts.open("x",encoding="utf-8",newline="\n") as f:
        for name in spec["targets"]:
            path=out/f"{mode}-{name}.log"
            rc,b=execute(current,target_current,flags(mode),name,path)
            prior_rc=None;prior=None;prior_path=None
            if rc!=0:
                prior_path=out/f"prior-{mode}-{name}.log"
                prior_rc,prior=execute(previous,target_prior,flags(mode,True),name,prior_path)
            status=classify(b,prior,rc,prior_rc,name)
            record={"shard":which,"mode":mode,"name":name,"status":status,"candidate":M["candidate"],"prior":M["prior"],
                "flags":flags(mode),"prior_flags":flags(mode,True),"rc":rc,"prior_rc":prior_rc,"current_sha256":sha(b),
                "prior_sha256":sha(prior) if prior is not None else None,"run_id":os.environ["GITHUB_RUN_ID"],"workflow_head":os.environ["GITHUB_SHA"]}
            f.write(json.dumps(record,sort_keys=True)+"\n");f.flush();os.fsync(f.fileno())
            counts[status]=counts.get(status,0)+1
            print(f"C1_R5_WINDOWS_CONTINUATION_TARGET {mode} {name} {status} rc={rc} prior_rc={prior_rc}",flush=True)
            if status=="unproven":
                print(b.decode("utf-8",errors="strict"),flush=True)
                if prior is not None:print(prior.decode("utf-8",errors="strict"),flush=True)
    print(f"C1_R5_WINDOWS_SHARD_COMPLETE {which} {counts}",flush=True)
    assert not counts.get("unproven"),("NEW_OR_UNPROVEN",counts)
    # A complete inherited-red shard is not relabelled as green.
    assert not counts.get("runtime_inherited") and not counts.get("compiler_inherited"),("INHERITED_RED",counts)

def original(archive):
    b=archive.read_bytes();assert len(b)==M["original_archive_bytes"] and sha(b)==M["original_archive_sha256"]
    result={}
    with zipfile.ZipFile(archive) as z:
        names=z.namelist()
        assert len(names)==M["original_archive_entries"] and len(set(names))==len(names)
        assert all("/" not in name and "\\" not in name and name.endswith(".log") for name in names)
        current={n.removeprefix("native-fallback-off-").removesuffix(".log") for n in names if n.startswith("native-fallback-off-")}
        prev={n.removeprefix("native-fallback-prior-off-").removesuffix(".log") for n in names if n.startswith("native-fallback-prior-off-")}
        assert current==set(OLD)|{M["partial_off"]} and prev=={n for n,s in OLD.items() if s!="pass"}
        assert not any(n.startswith("native-fallback-on-") or n.startswith("native-fallback-prior-on-") for n in names)
        partial=z.read("native-fallback-off-"+M["partial_off"]+".log")
        assert not good(partial) and signature(partial,M["partial_off"]) is None
        assert not any(x.startswith("test result:") for x in lines(partial))
        for n,status in OLD.items():
            cur=z.read(f"native-fallback-off-{n}.log")
            # Prior original stdout terminal receipt (archived by exact
            # cancelled job) established pass/failed exit; re-check the
            # complete underlying raw diagnostics, never infer completion.
            if status=="pass":assert good(cur),n
            else:
                p=z.read(f"native-fallback-prior-off-{n}.log")
                a=signature(cur,n);q=signature(p,n)
                assert a is not None and a==q and a[0]+"_inherited"==status,n
            result[("off",n)]=status
    assert len(result)==203
    print("C1_R5_WINDOWS_ORIGINAL_EVIDENCE_OK exact_archive=1 complete=203 partial_excluded=1",flush=True)
    return result
def aggregate(archive,shards):
    result=original(archive)
    expected_dirs={"c1-r5-win-shard-"+x for x in M["shards"]}
    assert {p.name for p in shards.iterdir()}==expected_dirs
    for which,spec in M["shards"].items():
        d=shards/("c1-r5-win-shard-"+which);mode=spec["mode"]
        rows=[json.loads(x) for x in (d/"receipts.jsonl").read_text(encoding="utf-8").splitlines()]
        assert [r["name"] for r in rows]==spec["targets"],which
        expected_files={"receipts.jsonl"}
        for r in rows:
            n=r["name"];key=(mode,n)
            assert key not in result and r["mode"]==mode and r["shard"]==which
            assert r["candidate"]==M["candidate"] and r["prior"]==M["prior"]
            assert r["flags"]==flags(mode) and r["prior_flags"]==flags(mode,True)
            assert r["run_id"]==os.environ["GITHUB_RUN_ID"] and r["workflow_head"]==os.environ["GITHUB_SHA"]
            cn=f"{mode}-{n}.log";expected_files.add(cn);cur=(d/cn).read_bytes();assert sha(cur)==r["current_sha256"]
            prior=None
            if r["rc"]!=0:
                pn=f"prior-{mode}-{n}.log";expected_files.add(pn);prior=(d/pn).read_bytes();assert sha(prior)==r["prior_sha256"]
            status=classify(cur,prior,r["rc"],r["prior_rc"],n);assert status==r["status"],n
            result[key]=status
        assert {p.name for p in d.iterdir()}==expected_files,which
    assert set(result)=={(m,n) for m in ("off","on") for n in EXPECTED}
    assert len(result)==464
    counts={m:{s:sum(v==s and k[0]==m for k,v in result.items()) for s in ("pass","runtime_inherited","compiler_inherited","unproven")} for m in ("off","on")}
    unknown=[(m,n) for (m,n),v in result.items() if v=="unproven"]
    print("C1_R5_WINDOWS_UNION_COMPLETE",json.dumps({"original":203,"continuation":261,"outcomes":counts,"unknown":unknown},sort_keys=True),flush=True)
    assert not unknown,("NEW_OR_UNPROVEN",unknown)
    inherited=[(m,n,v) for (m,n),v in result.items() if v!="pass"]
    print(f"C1_R5_WINDOWS_COMPLETE_WITH_INHERITED_RED inherited={len(inherited)}",flush=True)
    assert not inherited,("INHERITED_RED",inherited)

if __name__=="__main__":
    import sys
    command,*args=sys.argv[1:]
    if command=="shard":shard(args[0],*(Path(x).resolve() for x in args[1:]))
    elif command=="aggregate":aggregate(*(Path(x).resolve() for x in args))
    else:raise ValueError(command)
