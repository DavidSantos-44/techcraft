"""Canonical local metadata admission; synthetic data only."""
import json, pathlib, subprocess, sys, tempfile, zipfile, warnings
exe=pathlib.Path(sys.argv[1]).resolve(strict=True)
name="data/minecraft/worldgen/structure_set/end_cities.json"
rows={"placement":{"type":"minecraft:random_spread","spacing":31,"separation":9,"salt":173,"spread_type":"triangular"},"structures":[{"structure":"minecraft:end_city","weight":1}]}
raw=json.dumps(rows).encode()
with tempfile.TemporaryDirectory(prefix="tc-city-placement-") as tmp:
    root=pathlib.Path(tmp).resolve()
    def make(stem,entries):
        path=root/(stem+".jar")
        with warnings.catch_warnings():
            warnings.simplefilter("ignore",UserWarning)
            with zipfile.ZipFile(path,"w") as z:
                for k,v in entries:z.writestr(k,v)
        return path
    def check(path,ok,mark=None):
        p=subprocess.run([str(exe),str(path)],capture_output=True,text=True,encoding="utf8",errors="replace",timeout=15)
        print(p.stdout,p.stderr,flush=True)
        assert (p.returncode==0)==ok
        if mark:assert mark in p.stdout+p.stderr
    good=make("good",[(name,raw)])
    before=good.read_bytes()
    check(good,True,"END_CITY_LOCAL_CATALOG_OK spacing=31 separation=9 salt=173 spread=Triangular")
    check(make("duplicate",[(name,raw),(name,raw)]),False,"duplicate")
    check(make("absent",[("other/"+name,raw)]),False,"absent")
    malformed=raw.replace(b'"salt": 173',b'"salt": -1')
    check(make("bad",[(name,malformed)]),False,"unsupported")
    assert good.read_bytes()==before
    print("END_CITY_LOCAL_CATALOG_PROCESS_OK exact_entry=1 source_unchanged=1 duplicate_refused=1 missing_refused=1 malformed_refused=1 synthetic=1")
