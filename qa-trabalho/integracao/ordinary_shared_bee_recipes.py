"""Exact shared regression recipe replay for the appended Bee correction.

Reads a pinned repository-owned workflow at a known commit, validates all
step identities, and emits local scripts only. No refs, assets or product
state are changed. The outer workflow runs them in isolated CI worktrees.
"""
import hashlib
import os
import pathlib
import re
import subprocess
import sys

SHARED="b30284a8be65d87b0b6c034847da959a3121b400"
FIX="647d284079a04edda10113223346ee6ea12bd8e4"
R2="8930f66f87a8467fb8268b9e6074444ad557bd33"
RENDER="jogo/src/render/mod.rs"
RECIPE=".github/workflows/gate-ordinary-survival-infestation-magma-llama-lava-shulker-integration.yml"
RECIPE_BLOB="5bd3132bd3411e0ad02c7338bfc24652e51375df"
NEW_RECIPE=".github/workflows/gate-ordinary-survival-infestation-magma-llama-lava-shulker-bee-integration.yml"
NEW_DOC="docs/QA-ORDINARY-SURVIVAL-INFESTATION-MAGMA-LLAMA-LAVA-SHULKER-BEE-INTEGRATION.md"
THIS="qa-trabalho/integracao/ordinary_shared_bee_recipes.py"
MARKER=b"\n\n// BEGIN ordinary bee melee effects and wear diagnostic (test only)."
BEGIN=b"    fn attack_bee_qa(&mut self,eye:Vec3,dir:Vec3)->bool{"
END=b"    fn armor_stand_vertices_qa"

SUITES={
    "native-author-reader": [
        "Exact composed source, historical scopes and native recipes",
        "Fresh initial seven exact native authored worlds only",
        "Exact initial archive witness manifest (not distributed)",
        "Independently built exact current and c1 native read-only initial archive readers",
        "Exact initial manifest and native tree unchanged by both readers",
        "Independent exact pristine initial archive clones (five cases)",
        "Actual native App cold swim and concurrent hide preflight (five independent tests)",
        "Exact five changed native saves and no unintended clone edits (before prior readers)",
        "Independently compiled current and exact c1 readers of five actual post-activity archives",
        "Exact changed clone archives and receipts remain read-only after both readers",
        "Exact shared magma disposable clone of all seven initial archives",
        "Actual shared magma native held movement and potion consumption from cold archive",
        "Exact magma clone final target and three actual archive receipts",
        "Independent current and exact c1 reader of actual magma archive receipts",
        "Actual magma archive clone and receipts still byte-identical after both readers",
        "Pristine initial author tree unchanged even if a preflight case failed",
        "Exact full seven initial files and normalized manifest unchanged versus shared author"
    ],
    "llama-correction": [
        "Exact composed source, historical scopes and native recipes",
        "Reproduce actual unchanged diagnostic on detached exact parent",
        "Actual native corrected held-left and eight SaveTitle cold reopens",
        "Compare actual native observations and raw archive bytes",
        "Detached exact c1 reader of both actual ordinary archive cohorts",
        "Original g38 spit/contact and carriage controls unchanged",
        "Existing native aldeia, survival and local sound controls"
    ],
    "stone-lava-correction": [
        "Exact composed source, historical scopes and native recipes",
        "Native geometry, engine controls, actual Q and cold archives",
        "Exact original diagnostic and its native archive reader",
        "Exact prior native witness, bit comparisons and reader of corrected files",
        "Independent inherited drop and fluid controls"
    ],
    "shulker-correction": [
        "Exact composed source, historical scopes and native recipes",
        "Reproduce actual unchanged diagnostic on detached exact parent",
        "Exact test-only enchanted native control on old production",
        "Actual same-shared-parent baseline with exact old diagnostic and enchanted fixtures only",
        "Actual native corrected held-left and eight SaveTitle cold reopens",
        "Compare actual native observations and raw archive bytes",
        "Detached exact c1 reader of both actual ordinary archive cohorts",
        "Original shulker native App and engine controls unchanged",
        "Existing native survival, save and shulker inventory controls"
    ]
}

def git(*args):
    return subprocess.check_output(["git",*args])

def handler(data):
    assert data.count(BEGIN)==1
    start=data.index(BEGIN)
    finish=data.index(END,start)
    return data[start:finish]

def step(raw,name):
    marker=b"\n      - name: "+name.encode("utf-8")+b"\n"
    assert raw.count(marker)==1,name
    start=raw.index(marker)
    finish=raw.index(b"\n      - ",start+len(marker))
    return raw[start:finish]

def verify_bee_steps(current,previous):
    # Exact historical Bee gates are retained. The sole historical c1
    # source lookup changes from the former HEAD^ to explicit R2, while
    # current paired readers use the true shared-parent baseline roots.
    exact=["Detached exact R2 ordinary native diagnostic and its actual archive reader",
           "R2 exact existing bee App and engine save controls unchanged",
           "R2 exact existing natural generation isolation, survival and drop persistence",
           "Identical enchanted native witness appended to exact R2 only after prior gates",
           "Corrected native release, held-left and cold 12 archives",
           "Existing bee App and engine save controls unchanged",
           "Existing natural generation isolation, survival and drop persistence"]
    for name in exact:assert step(current,name)==step(previous,name),name
    name="Independent c1 reader of unchanged R2 before any test-only baseline additions"
    old=step(previous,name)
    a=b'baseline=subprocess.check_output(["git","show","HEAD^:"+p])'
    b=b'baseline=subprocess.check_output(["git","show","'+R2.encode()+b':"+p])'
    assert old.count(a)==1 and step(current,name)==old.replace(a,b,1)
    for name in ("Current enchanted legacy native witness and paired archive readers","Independent c1 corrected and paired native archive readers"):
        old=step(previous,name)
        a=b'TC_BEE_MELEE_BASELINE_ROOT="$RUNNER_TEMP/bee-melee-baseline"'
        b=b'TC_BEE_MELEE_ENCHANT_BASELINE_ROOT="$RUNNER_TEMP/bee-melee-r2-enchant"'
        assert old.count(a)==old.count(b)==1
        assert step(current,name)==old.replace(a,b'TC_BEE_MELEE_BASELINE_ROOT="$RUNNER_TEMP/bee-melee-shared-baseline"',1).replace(b,b'TC_BEE_MELEE_ENCHANT_BASELINE_ROOT="$RUNNER_TEMP/bee-melee-shared-enchant"',1)
    name="Paired measured first and second held frame observations"
    old=step(previous,name)
    new=step(current,name)
    a=b'old=root/"bee-melee-shared-baseline.log"'
    b=b'olde=root/"bee-melee-shared-enchant.log"'
    assert new.count(a)==new.count(b)==1
    new=new.replace(a,b'old=root/"bee-melee-baseline.log"',1).replace(b,b'olde=root/"bee-melee-r2-enchant.log"',1)
    begin=b'          historical=root/"bee-melee-baseline.log";historicale=root/"bee-melee-r2-enchant.log"\n'
    end=b'          print("BEE_SHARED_HISTORICAL_OBSERVATIONS_OK plain=12 enchanted=2 exact_same_shared_parent=1")\n'
    assert new.count(begin)==new.count(end)==1
    new=new[:new.index(begin)]+new[new.index(end)+len(end):]
    assert new==old
    print("BEE_SHARED_EXACT_BEE_RECIPE_OK prior_historical_blocks=7 c1_R2_pin=1 current_pair_roots_only=2 measured_old_recipe_exact=1",flush=True)

def verify():
    assert git("rev-parse","HEAD^").strip().decode()==SHARED
    assert set(git("diff","--name-only",SHARED,"HEAD").decode().splitlines())=={RENDER,NEW_RECIPE,NEW_DOC,THIS}
    assert git("rev-parse",SHARED+":"+RENDER).strip()==b"e910e6a6d885066330367faf8ef150c965500f9e"
    assert git("rev-parse",FIX+":"+RENDER).strip()==b"713af81bef27dd1c6d96dffefff7accece754b38"
    assert git("rev-parse",R2+":"+RENDER).strip()==b"87e23674342498d038e600a73bedfbe6a48a5db1"
    assert git("rev-parse",SHARED+":"+RECIPE).strip().decode()==RECIPE_BLOB
    assert git("rev-parse","HEAD:"+RECIPE).strip().decode()==RECIPE_BLOB
    assert git("show","HEAD:"+RECIPE)==git("show",SHARED+":"+RECIPE)
    assert git("rev-parse",FIX+":.github/workflows/qa-ordinary-bee-melee-fix.yml").strip()==b"3768f42ea8ea19ae685cf9f1ba5d50d4ce69293e"
    parent=git("show",SHARED+":"+RENDER)
    old=git("show",R2+":"+RENDER)
    fixed=git("show",FIX+":"+RENDER)
    current=git("show","HEAD:"+RENDER)
    a,b=handler(old),handler(fixed)
    assert handler(parent)==a and parent.count(a)==1
    assert MARKER not in parent and fixed.count(MARKER)==current.count(MARKER)==1
    suffix=MARKER+fixed.split(MARKER,1)[1]
    assert current==parent.replace(a,b,1)+suffix
    assert current.replace(b,a,1)[:-len(suffix)]==parent
    lava=git("show","0f7a6a2c7fec62d6a93d963c54a4d909b57cd9ea:"+RENDER)
    lm=b"\n\n// BEGIN ordinary lava stone actual native matrix (test only)."
    sm=b"\n\n// BEGIN ordinary shulker zero/negative melee correction (test only)."
    assert lava.count(lm)==parent.count(lm)==current.count(lm)==1
    lava_tail=lm+lava.split(lm,1)[1]
    parent_tail=lm+parent.split(lm,1)[1]
    assert parent_tail.startswith(lava_tail+sm) and current.split(lm,1)[1]==parent.split(lm,1)[1]+suffix
    print("BEE_SHARED_LAVA_TAIL_OK prior_0f7_exact=1 shared_shulker_tail=1 bee_append_only=1 old_reader_boundary_preserved=1",flush=True)
    verify_bee_steps(git("show","HEAD:"+NEW_RECIPE),git("show",FIX+":.github/workflows/qa-ordinary-bee-melee-fix.yml"))
    assert git("diff","--name-only",SHARED,"HEAD","--","jogo").decode().splitlines()==[RENDER]
    print("BEE_SHARED_EXACT_SCOPE_OK one_production_handler=1 exact_fixed_test_suffix=1 all_other_shared_render_bytes=1 prior_workflow_exact=1",flush=True)

def blocks(suite,raw):
    text=raw.decode("utf-8")
    assert SUITES.get(suite)
    jobs=text.split("\njobs:\n",1)[1]
    parts=re.split(r"^  ([a-z-]+):$",jobs,flags=re.M)
    assert set(parts[1::2])==set(SUITES)
    section=dict(zip(parts[1::2],parts[2::2]))[suite]
    steps=re.split(r"(?m)(?=^      - )",section)
    result=[]
    for block in steps:
        if not block.startswith("      - name: "):continue
        name=block.splitlines()[0][14:]
        if name not in SUITES[suite]:
            assert name.startswith(("Linux compile","Linux native","Retain native","Retain diagnostic")),name
            continue
        assert block.count("\n        run: |\n")==1,name
        meta,body=block.split("\n        run: |\n",1)
        assert all(not x or x.startswith("          ") for x in body.splitlines()),name
        body="\n".join(x[10:] if x else x for x in body.splitlines())+"\n"
        cwd=re.search(r"(?m)^        working-directory: (.+)$",meta)
        cwd=cwd.group(1) if cwd else ("." if suite=="native-author-reader" else "jogo")
        assert cwd in (".","jogo")
        always="        if: always() && steps.clone.outcome == 'success'" in meta
        assert not re.search(r"(?m)^        if:",meta) or always,name
        clone="        id: clone" in meta
        result.append((name,cwd,always,clone,body))
    assert [x[0] for x in result]==SUITES[suite],(suite,[x[0] for x in result])
    assert sum(x[2] for x in result)==(1 if suite=="native-author-reader" else 0)
    assert sum(x[3] for x in result)==(1 if suite=="native-author-reader" else 0)
    assert result[0][0]=="Exact composed source, historical scopes and native recipes"
    return result

def reader_bound(suite,name,body):
    # Prior llama/Shulker readers took their exact shared test suffix
    # through EOF. Bee is appended now, so recover exactly that previous
    # suffix from the shared Git object after checking current prefix.
    if suite not in ("llama-correction","shulker-correction") or not name.startswith("Detached exact c1 reader"):return body,False
    old='candidate=subprocess.check_output(["git","show","HEAD:"+p])'
    new='candidate_now=subprocess.check_output(["git","show","HEAD:"+p])\n'
    new+='candidate=subprocess.check_output(["git","show","'+SHARED+':"+p])\n'
    new+='assert candidate_now.count(marker)==candidate.count(marker)==1\n'
    new+='assert candidate_now.split(marker,1)[1].startswith(candidate.split(marker,1)[1])'
    assert body.count(old)==1
    return body.replace(old,new,1),True

def prepare(suite):
    verify()
    raw=git("show",SHARED+":"+RECIPE)
    assert git("show","HEAD:"+RECIPE)==raw
    result=blocks(suite,raw)
    temp=pathlib.Path(os.environ["RUNNER_TEMP"])/"bee-shared-recipe"
    temp.mkdir()
    wrapper=['set -euo pipefail','root="$PWD"','dir="$RUNNER_TEMP/bee-shared-recipe"','scope="$RUNNER_TEMP/bee-shared-exact-parent"',
             'if [ "$RUNNER_OS" = Windows ]; then dir="$(cygpath -u "$dir")"; scope="$(cygpath -u "$scope")"; fi',
             'status=0','clone_ok=0','run_one() { (cd "$1"; bash "$2"); }']
    bounded=0
    for idx,(name,cwd,always,clone,body) in enumerate(result):
        actual,changed=reader_bound(suite,name,body);bounded+=int(changed)
        file=f"step-{idx:02}.sh"
        (temp/file).write_bytes(actual.encode("utf-8"))
        prior_hash=hashlib.sha256(body.encode("utf-8")).hexdigest()
        actual_hash=hashlib.sha256(actual.encode("utf-8")).hexdigest()
        print(f"BEE_SHARED_RECIPE_STEP suite={suite} index={idx} original_sha256={prior_hash} replay_sha256={actual_hash} eof_tail_bounded={int(changed)} name={name}",flush=True)
        if idx==0:
            wrapper.extend(('if run_one "$scope" "$dir/'+file+'"; then :; else status=$?; exit "$status"; fi',
                            'git -C "$scope" diff --exit-code','git worktree remove "$scope"'))
            continue
        where='"$root"' if cwd=="." else '"$root/jogo"'
        condition='[ "$clone_ok" = 1 ]' if always else '[ "$status" = 0 ]'
        wrapper.append("if "+condition+"; then")
        success="clone_ok=1" if clone else ":"
        wrapper.append('  if run_one '+where+' "$dir/'+file+'"; then '+success+'; else rc=$?; if [ "$status" = 0 ]; then status=$rc; fi; fi')
        wrapper.append("fi")
    assert bounded==(1 if suite in ("llama-correction","shulker-correction") else 0)
    wrapper.extend(('echo "BEE_SHARED_RECIPE_COMPLETE suite='+suite+' status=$status steps='+str(len(result))+' exact_prior_scope=1 eof_tail_bounded='+str(bounded)+'"','exit "$status"'))
    (temp/"run.sh").write_bytes(("\n".join(wrapper)+"\n").encode("utf-8"))
    print(f"BEE_SHARED_RECIPE_PREPARED suite={suite} steps={len(result)} exact_prior_scope=1 eof_tail_bounded={bounded}",flush=True)

if __name__=="__main__":
    if sys.argv[1:]==["verify"]:verify()
    elif len(sys.argv)==3 and sys.argv[1]=="prepare":prepare(sys.argv[2])
    else:raise AssertionError("explicit exact recipe mode")
