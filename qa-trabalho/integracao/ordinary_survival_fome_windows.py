"""Independent Windows foreground Fome gameplay QA on exact R8 controller.
Native archives and exact load/save paths, never injected elapsed/HP/input.
The only intentional death receipt is an exact native stdout line in Hard.
"""
import os,subprocess,sys,time,ctypes
from ctypes import wintypes
from pathlib import Path
import ordinary_survival_physical_windows as r8

SLUG="01-fome"
DEATH="Você morreu."
ROW=next(x for x in r8.ROWS if x["slug"]==SLUG)

def strict_death_prefix(raw,expected):
    """Exclude solely the expected exact native stdout death receipt for
    inherited zero-error checking. Original bytes retained and checked."""
    lines=raw.splitlines(keepends=True)
    exact=[x for x in lines if x in (DEATH.encode("utf-8")+b"\n",DEATH.encode("utf-8")+b"\r\n")]
    assert len(exact)==expected,("unexpected exact death count",len(exact),expected)
    rest=b"".join(x for x in lines if x not in exact)
    # Every other line, including disguised/duplicate death, is still
    # subject to the exact R8 error/termination/death rejection.
    r8.preclose_guard(rest)
    return rest

def verify_close(pre_game,post_game,pre_stdout,post_stdout,death):
    assert post_game.startswith(pre_game) and post_stdout.startswith(pre_stdout)
    clean_game=strict_death_prefix(pre_game,0)
    clean_stdout=strict_death_prefix(pre_stdout,int(death))
    return r8.verify_shutdown_pair(clean_game,clean_game+post_game[len(pre_game):],
        clean_stdout,clean_stdout+post_stdout[len(pre_stdout):])

def exact_death_count(log):
    return sum(x==DEATH for x in log.splitlines())

def no_death(p,h,stdout,seconds):
    # Real wall wait; never use its length as simulation evidence.
    deadline=time.monotonic()+seconds
    while time.monotonic()<deadline:
        assert p.poll() is None and r8.u.GetForegroundWindow()==h
        assert DEATH not in r8.read(stdout)
        time.sleep(.25)
    assert p.poll() is None and r8.u.GetForegroundWindow()==h
    assert DEATH not in r8.read(stdout)

# First actual Windows run (52892111091) observed six ambiguous frames
# for ~8 s after one physical Title Enter. R8's accepted first entries
# needed a passive retry, and the separate seven-world run showed an
# unresolved presentation change after ~23 s. Cause is not established.
# Allow only passive observation up to the exact older card/diamond
# predicate. Never submit another key or lower its RGB requirements.
def observe_worlds_passive(p,h,out,label):
    start=time.monotonic()
    attempts=[]
    for attempt in range(32):
        assert p.poll() is None and r8.u.GetForegroundWindow()==h
        path=out/(f"{label}-worlds-ready-{attempt}.png")
        digest,selected=r8.screenshot(h,path,menu=True,readiness=True)
        assert p.poll() is None and r8.u.GetForegroundWindow()==h
        attempts.append((path,digest))
        print(f"FOME_PHYSICAL_WORLDS_PASSIVE phase={label} attempt={attempt} selected={selected} elapsed_s={time.monotonic()-start:.3f} sha={digest}",flush=True)
        if selected is not None:
            print(f"COMPOSITE_PHYSICAL_WORLDS_READY selected={selected} six_cards_exact=1 gold_diamond=1 sha={digest} attempt={attempt}",flush=True)
            return
        time.sleep(.5)
    # A failed full gate already keeps every frame in the original
    # artifact. Also upload a small exact-byte subset for diagnosis:
    # title immediately before Enter, earliest/prior-budget/middle/
    # final samples; no conversion, derived pixels, or game writes.
    dest=out/"worlds-diagnostic";dest.mkdir()
    title=max(out.glob(label+"-before-play-title-*.png"),
              key=lambda x:int(x.stem.rsplit("-",1)[1]))
    picked=[(title,r8.sha(title))]+[attempts[i] for i in (0,5,15,31)]
    rows=[]
    for path,digest in picked:
        assert r8.sha(path)==digest
        r8.copy(path,dest/path.name)
        size=path.stat().st_size
        assert r8.sha(dest/path.name)==digest
        rows.append(f"{path.name} {size} {digest}")
    total=sum(path.stat().st_size for path,_ in picked)
    assert total<16*1024*1024,("unexpected diagnostic size",total)
    r8.write(dest/"sha256.txt",("\n".join(rows)+"\n").encode("utf-8"))
    print(f"FOME_PHYSICAL_WORLDS_DIAGNOSTIC_OK phase={label} captures=5 exact_png_bytes=1 total={total} attempts=32 no_more_input=1",flush=True)
    raise AssertionError(f"actual Worlds presentation ambiguous: {label}; no further input")

# R2 actual Windows run 52897367894 proved native world load after
# one Enter, but all four early Playing samples had heart_transfer=[]
# and crosshair=False. R8's first Fome selection->visible HUD took
# 5.42s; on the slower R2 runner the first HUD sample was at 5.25s
# and the fourth at 7.74s. Native shell_ui.rs open_world calls
# load_save_from (load receipt), then meta/visual hooks, then goto
# Playing/set_grab; the receipt is not evidence of a presented HUD.
# This is a bounded passive observation, not a claimed cause or waiver.
def playing_predicate(heart,px):
    # Exact R8 playing_observe classifier, including both transfers.
    fit=[srgb for srgb in (False,True) if all(r8.delta(p,r8.enc(col,srgb))<=3 for p,(_,_,col) in zip(px[:len(heart)],heart))]
    cross_ok=all(min(p)>=230 for p in px[len(heart):])
    return fit,cross_ok

def playing_compact_failure(out,label,attempts,old_limit,heart,cross,stdout,log):
    assert attempts
    dest=out/"playing-diagnostic";dest.mkdir()
    # Exact immutable PNG and same-frame sample files from first,
    # original cutoff, middle and last attempts, at most four PNGs.
    selected=sorted({0,min(old_limit-1,len(attempts)-1),len(attempts)//2,len(attempts)-1})
    manifest=[]
    for i in selected:
        tag,digest=attempts[i]
        png=out/(tag+".png")
        assert r8.sha(png)==digest
        for suffix in (".png","-points.txt","-pixels.txt"):
            src=out/(tag+suffix);dst=dest/src.name
            r8.copy(src,dst)
            manifest.append(f"{dst.name} {dst.stat().st_size} {r8.sha(dst)}")
        assert r8.sha(dest/png.name)==digest
    geometry=("\n".join(f"HEART {x},{y} raw={col}" for x,y,col in heart)+"\n"+
              "\n".join(f"CROSS {x},{y}" for x,y in cross)+"\n").encode("ascii")
    r8.write(dest/"expected-native-geometry.txt",geometry)
    manifest.append(f"expected-native-geometry.txt {len(geometry)} {r8.sha(dest/'expected-native-geometry.txt')}")
    # Snapshot the actual native log/launcher stdout as raw bytes;
    # do not require a live appendable file to remain unchanged later.
    for src,name in ((stdout,"native-stdout-snapshot.log"),(log,"native-game-snapshot.log")):
        snapshot=r8.plain(src).read_bytes();r8.write(dest/name,snapshot)
        assert (dest/name).read_bytes()==snapshot
        manifest.append(f"{name} {len(snapshot)} {r8.sha(dest/name)}")
    r8.write(dest/"sha256.txt",("\n".join(manifest)+"\n").encode("ascii"))
    total=sum(p.stat().st_size for p in dest.iterdir())
    assert total<24*1024*1024,("compact Playing diagnostic exceeded bound",total)
    print(f"FOME_PHYSICAL_PLAYING_DIAGNOSTIC_OK phase={label} captures={len(selected)} exact_png_samples=1 native_raw_logs=1 total={total} attempts={len(attempts)} no_more_input=1",flush=True)

def observe_playing_passive(p,h,on,env,out,label,old_limit,stdout,log,expected_deaths):
    assert (old_limit,expected_deaths) in ((4,0),(8,1))
    assert p.poll() is None and r8.u.GetForegroundWindow()==h
    rect=wintypes.RECT();origin=wintypes.POINT();owner=wintypes.DWORD()
    assert r8.u.GetClientRect(h,ctypes.byref(rect)) and r8.u.ClientToScreen(h,ctypes.byref(origin))
    assert r8.u.GetWindowThreadProcessId(h,ctypes.byref(owner)) and owner.value>0
    size=(rect.right-rect.left,rect.bottom-rect.top);top_left=(origin.x,origin.y);pid=owner.value
    _,_,heart,cross=r8.geometry(h,on,env)
    points=[(x,y) for x,y,_ in heart]+list(cross)
    start=time.monotonic();attempts=[]
    def guard():
        assert p.poll() is None and r8.u.GetForegroundWindow()==h
        origin=wintypes.POINT();owner=wintypes.DWORD()
        assert r8.u.GetClientRect(h,ctypes.byref(rect)) and r8.u.ClientToScreen(h,ctypes.byref(origin))
        assert r8.u.GetWindowThreadProcessId(h,ctypes.byref(owner)) and owner.value==pid
        assert (rect.right-rect.left,rect.bottom-rect.top)==size and (origin.x,origin.y)==top_left
        native=r8.read(stdout);count=exact_death_count(native)
        assert count==expected_deaths and (DEATH not in native or count==1)
    try:
        for attempt in range(32):
            if time.monotonic()-start>=90:break
            guard()
            tag=f"{label}-playing-{attempt}"
            digest,px=r8.actual_samples(h,out,tag,points)
            guard()
            attempts.append((tag,digest))
            assert len(px)==len(points)
            fit,cross_ok=playing_predicate(heart,px)
            print(f"SURV_PHYSICAL_PLAYING_PIXELS heart_transfer={fit} crosshair={cross_ok} sha={digest}",flush=True)
            print(f"FOME_PHYSICAL_PLAYING_PASSIVE phase={label} attempt={attempt} heart_transfer={fit} crosshair={cross_ok} elapsed_s={time.monotonic()-start:.3f} sha={digest}",flush=True)
            if fit and cross_ok and time.monotonic()-start<90:
                print(f"FOME_PHYSICAL_PLAYING_READY phase={label} heart_cross_exact=1 no_input=1 sha={digest} attempt={attempt}",flush=True)
                return
            time.sleep(.2)
    except Exception:
        # Retain any already verified frames without submitting input or
        # pretending a lost foreground/process is a valid observation.
        if attempts:playing_compact_failure(out,label,attempts,old_limit,heart,cross,stdout,log)
        raise
    playing_compact_failure(out,label,attempts,old_limit,heart,cross,stdout,log)
    raise AssertionError(("actual Playing HUD ambiguous; no further input",label))

def enter(p,h,root,stdout,out,label,on,env,hard,log):
    before=r8.save_map(root);offset=len(r8.read(stdout))
    path=root/"mundos"/SLUG/"mundo.dvxl"
    r8.observe_title(h,out,label+"-before-play",0)
    r8.physical_play_enter_once(h);observe_worlds_passive(p,h,out,label)
    order=r8.native_order(root,on,env,out,label);rank=order.index(ROW)
    _,selected=r8.screenshot(h,out/(label+"-menu-before.png"),menu=True)
    if selected!=rank:r8.click_world_row(h,rank)
    _,selected_after=r8.screenshot(h,out/(label+"-menu-confirm.png"),menu=True,readiness=True)
    assert selected_after==rank
    print(f"FOME_PHYSICAL_WORLD_SELECTED phase={label} rank={rank} native_order_and_pixels=1",flush=True)
    r8.key(h,13);r8.wait_path(p,stdout,"Mundo carregado de ",path,offset)
    # HP1 in Hard has a half first heart; the R8 full-heart playing
    # observer does not apply. Exact native load + actual death log +
    # explicit native death title/card pixels are mandatory instead.
    if not hard:observe_playing_passive(p,h,on,env,out,label,4,stdout,log,0)
    assert r8.save_map(root)==before
    return path,before

def category(rgb):
    r,g,b=rgb
    if g-r>=20 and g-b>=20:return "active"
    if b-g>=12 and g-r>=12:return "blue"
    return "ambiguous"

def death_geometry(h,on,off,env,out,label):
    rect=wintypes.RECT();assert r8.u.GetClientRect(h,ctypes.byref(rect))
    w,ht=rect.right-rect.left,rect.bottom-rect.top
    a=r8.native_read(on,["ui",w,ht],env);b=r8.native_read(off,["ui",w,ht],env)
    r8.write(out/(label+"-death-ui-current.log"),a.encode("utf-8"))
    r8.write(out/(label+"-death-ui-c1.log"),b.encode("utf-8"))
    assert a==b
    body=[[],[]];gold=[[],[]];title=[];centers={};marker=[]
    for line in a.splitlines():
        v=line.split();kind=v[0]
        if kind in ("DEATH_BODY","DEATH_GOLD"):
            row,x,y=map(int,v[1:]);assert row in (0,1)
            (body if kind=="DEATH_BODY" else gold)[row].append((x,y))
        elif kind=="DEATH_CENTER":
            row,x,y=map(int,v[1:]);assert row in (0,1) and row not in centers
            centers[row]=(x,y)
        elif kind=="DEATH_TITLE":title.append(tuple(map(int,v[1:])))
        else:marker.append(line)
    assert [len(x) for x in body]==[9,9] and [len(x) for x in gold]==[9,9]
    assert sorted(centers)==[0,1] and len(title)>=12 and len(set(title))==len(title)
    assert marker==[f"FOME_DEATH_UI_OK width={w} height={ht} cards=2 title_points={len(title)} native_only=1"]
    pts=body[0]+body[1]+gold[0]+gold[1]+title
    assert len(set(pts))==len(pts) and all(0<=x<w and 0<=y<ht for x,y in pts)
    return (w,ht),pts

def classify_death(px,selected):
    assert selected in (0,1) and len(px)>=48
    rows=[{category(p) for p in px[9*i:9*(i+1)]} for i in (0,1)]
    gold=[r8.native_gold(px[18+9*i:18+9*(i+1)]) for i in (0,1)]
    title=px[36:]
    # Opaque source title RGB [1,.62,.52]; calibrate observed title
    # points to one of the exact native raw/sRGB transfer colors.
    fits=[srgb for srgb in (False,True) if all(r8.delta(p,r8.enc((1.,.62,.52),srgb))<=3 for p in title)]
    return rows==[{"active"} if i==selected else {"blue"} for i in (0,1)] and gold==[i==selected for i in (0,1)] and len(fits)==1,rows,gold,fits

def observe_death(h,geo,out,label,selected):
    size,pts=geo
    for attempt in range(16):
        rect=wintypes.RECT();assert r8.u.GetClientRect(h,ctypes.byref(rect))
        assert (rect.right-rect.left,rect.bottom-rect.top)==size
        digest,px=r8.actual_samples(h,out,f"{label}-death-{selected}-{attempt}",pts)
        ok,rows,gold,fits=classify_death(px,selected)
        print(f"FOME_PHYSICAL_DEATH_PIXELS selected={selected} rows={rows} gold={gold} title_transfer={fits} sha={digest}",flush=True)
        if ok:
            print(f"FOME_PHYSICAL_DEATH_READY selected={selected} actual_title_glyph=1 two_cards=1 sha={digest}",flush=True);return
        time.sleep(.25)
    raise AssertionError("actual Death title/card presentation ambiguous; no more input")

def death_ui_self_test():
    red=r8.enc((1.,.62,.52),True);green=(90,160,95);blue=(60,95,140);gold=(255,229,137);dark=(30,30,40)
    for sel in (0,1):
        px=[green if i==sel else blue for i in (0,1) for _ in range(9)]
        px += [gold if i==sel else dark for i in (0,1) for _ in range(9)] + [red]*12
        assert classify_death(px,sel)[0]
        assert not classify_death(px,1-sel)[0]
        for n in (0,18+9*sel,36):
            bad=px.copy();bad[n]=(23,23,23)
            assert not classify_death(bad,sel)[0]
    prefix=b"[unix=100 +1.000s] [INFO] actual frame fixture\n"
    line=DEATH.encode("utf-8")+b"\r\n"
    assert strict_death_prefix(prefix+line,1)==prefix
    for raw,n in ((prefix,1),(prefix+line,0),(prefix+line+line,1),(prefix+b"other "+line,1)):
        try:strict_death_prefix(raw,n)
        except AssertionError:pass
        else:raise AssertionError("expected death prefix refusal")
    print("FOME_PHYSICAL_PURE_CONTROLS_OK death_card_positive=2 pixel_refusals=8 death_prefix_refusals=4 actual_screen=0",flush=True)

def read_actual(pristine,root,phase,on,off,env,out):
    before=r8.inventory(root);pr=r8.inventory(pristine)
    a=r8.native_read(on,["case",pristine,root,phase],env)
    b=r8.native_read(off,["case",pristine,root,phase],env)
    r8.write(out/(phase+"-current-reader.log"),a.encode("utf-8"))
    r8.write(out/(phase+"-c1-reader.log"),b.encode("utf-8"))
    assert a==b and r8.inventory(root)==before and r8.inventory(pristine)==pr
    lines=a.splitlines()
    assert len(lines)==1 and lines[0].startswith("FOME_PHYSICAL_ARCHIVE_OK phase="+phase+" ")
    print(lines[0],flush=True)
    return dict(x.split("=",1) for x in lines[0].split()[1:])

def run(pristine,root,out,env,on,off,fo,fp,phase,wanted,delay,hard_mode=None):
    """Fresh actual process for every phase; no cfg/save modifications."""
    hard=hard_mode is not None
    stdout=out/(phase+"-stdout.log");log=root/"jogo.log";exe=root/r8.EXE;digest=r8.sha(exe)
    if log.exists():log.rename(out/(phase+"-prior-game.log"))
    with stdout.open("xb") as f:
        p=subprocess.Popen(["cmd.exe","/d","/c",r8.CMD],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
        try:
            r8.wait(p,lambda:"SURV_PHYSICAL_LAUNCHER_OK exact_root=1 updater_off=1" in r8.read(stdout),60)
            r8.wait(p,lambda:"primeiro frame apresentado" in r8.read(log),240)
            pid=r8.wait(p,lambda:r8.child(exe,p.pid),90);h=r8.wait(p,lambda:r8.hwnd_for(pid),90);r8.focus(h)
            r8.observe_title(h,out,phase+"-initial",0)
            r8.set_difficulty(h,root,on,env,out,phase+"-mode",wanted)
            path,before=enter(p,h,root,stdout,out,phase,on,env,hard,log)
            if hard:
                # No elapsed simulation injection, no key until actual
                # native death receipt and exact native two-card UI agree.
                def dead():
                    assert r8.u.GetForegroundWindow()==h
                    v=r8.read(stdout);n=exact_death_count(v)
                    assert n<=1 and (DEATH not in v or n==1)
                    return n==1
                r8.wait(p,dead,240);assert r8.save_map(root)==before
                geo=death_geometry(h,fo,fp,env,out,phase)
                observe_death(h,geo,out,phase,0)
                assert exact_death_count(r8.read(stdout))==1
                if hard_mode=="death-save":
                    r8.key(h,40);observe_death(h,geo,out,phase,1)
                    offset=len(r8.read(stdout));r8.key(h,13)
                    r8.wait_path(p,stdout,"Mundo e jogador salvos em ",path,offset)
                    print("FOME_PHYSICAL_DEATH_SAVE_ACTION_OK one_down=1 one_enter=1 real_death=1",flush=True)
                elif hard_mode=="respawn":
                    # Native selected Respawn (0) verified above. No
                    # blind click, no synthetic death/respawn callback.
                    r8.key(h,13);observe_playing_passive(p,h,on,env,out,phase+"-respawn",8,stdout,log,1)
                    assert exact_death_count(r8.read(stdout))==1 and r8.save_map(root)==before
                    offset=len(r8.read(stdout))
                    r8.observed_save_title(p,h,stdout,path,offset,out,phase)
                    print("FOME_PHYSICAL_RESPAWN_ACTION_OK one_enter=1 actual_playing_hud=1 real_death=1",flush=True)
                else:raise AssertionError("explicit Hard action")
            else:
                no_death(p,h,stdout,delay)
                r8.screenshot(h,out/(phase+"-idle.png"))
                offset=len(r8.read(stdout))
                r8.observed_save_title(p,h,stdout,path,offset,out,phase)
            r8.observe_title(h,out,phase+"-saved-title",0,attempts=32)
            after=r8.save_map(root)
            assert after[SLUG]!=before[SLUG] and all(after[k]==v for k,v in before.items() if k!=SLUG)
            assert r8.cfg_value(root)==wanted
            assert u_same(h,exe,p,pid)
            pre_game=log.read_bytes();pre_stdout=stdout.read_bytes()
            r8.write(out/(phase+"-preclose-game.log"),pre_game);r8.write(out/(phase+"-preclose-stdout.log"),pre_stdout)
            strict_death_prefix(pre_game,0);strict_death_prefix(pre_stdout,int(hard))
            r8.preclose_exact_paths(pre_stdout,root,[ROW])
            assert r8.u.PostMessageW(h,0x0010,0,0);p.wait(timeout=45);assert p.returncode==0
        except Exception:
            print("FOME_PHYSICAL_FAILED_STDOUT\n"+r8.read(stdout),flush=True)
            print("FOME_PHYSICAL_FAILED_GAME_LOG\n"+r8.read(log),flush=True)
            raise
        finally:
            if p.poll() is None:
                subprocess.run(["taskkill","/PID",str(p.pid),"/T","/F"],capture_output=True);p.wait(timeout=20)
            if log.is_file():r8.copy(log,out/(phase+"-game.log"))
    dropped=verify_close(pre_game,log.read_bytes(),pre_stdout,stdout.read_bytes(),hard)
    assert p.returncode==0 and r8.save_map(root)==after and r8.sha(exe)==digest
    print(f"FOME_PHYSICAL_SAVE_OK phase={phase} exact_other_saves=5 native_load_save=1 clean_exit0=1 hard_death={int(hard)} native_terminal_dropped={int(dropped)}",flush=True)
    return read_actual(pristine,root,phase,fo,fp,env,out)

def u_same(h,exe,p,pid):
    return p.poll() is None and r8.u.GetForegroundWindow()==h and r8.child(exe,p.pid)==pid

def ticks(receipt):return int(receipt["ticks"])

def main(pristine,manifest,release,launcher,work,on,off,fo,fp,source):
    assert os.name=="nt";work.mkdir();out=work/"evidence";out.mkdir()
    env=r8.clean_env(work);r8.shutdown_policy_self_test();death_ui_self_test()
    initial=r8.inventory(pristine)
    stage=r8.stage(pristine,manifest,release,launcher,work,source)
    staged=r8.inventory(stage)
    guard=work/"guard";r8.copytree_exact(stage,guard);r8.guard_negatives(guard,out,env)
    live=work/"actual-fome";r8.copytree_exact(stage,live)
    a=run(pristine,live,out,env,on,off,fo,fp,"easy-first","facil",12)
    b=run(pristine,live,out,env,on,off,fo,fp,"easy-cold","facil",12)
    # Stable floor is proven by TWO genuine archive states with actual
    # native elapsed clock >=100 ticks (one full starvation interval plus margin) each.
    assert ticks(a)>=100 and ticks(b)-ticks(a)>=100
    print("FOME_PHYSICAL_EASY_FLOOR_OK hp10_two_native_saves=1 cold_elapsed_ge100=1",flush=True)
    c=run(pristine,live,out,env,on,off,fo,fp,"normal-floor","normal",75)
    assert ticks(c)-ticks(b)>=800
    print("FOME_PHYSICAL_NORMAL_FLOOR_OK hp1_native_save=1 cold_elapsed_ge800=1",flush=True)
    # Two independent exact byte clones of the actual Normal checkpoint,
    # not authored HP1, not edited save. Both use physical Hard settings.
    normal=r8.inventory(live);death=work/"actual-death-save";respawn=work/"actual-respawn"
    r8.copytree_exact(live,death);r8.copytree_exact(live,respawn)
    assert r8.inventory(death)==normal and r8.inventory(respawn)==normal
    d=run(pristine,death,out,env,on,off,fo,fp,"hard-death-save","dificil",0,"death-save")
    assert ticks(d)-ticks(c)>=80 and d["ground_rows"]=="2" and d["inv_stone"]==d["inv_torch"]=="0"
    dc=run(pristine,death,out,env,on,off,fo,fp,"hard-death-cold","dificil",3)
    assert ticks(dc)>ticks(d)
    e=run(pristine,respawn,out,env,on,off,fo,fp,"hard-respawn-save","dificil",0,"respawn")
    assert ticks(e)-ticks(c)>=80
    ec=run(pristine,respawn,out,env,on,off,fo,fp,"hard-respawn-cold","dificil",3)
    assert ticks(ec)>ticks(e)
    assert r8.inventory(pristine)==initial and r8.inventory(stage)==staged and r8.inventory(guard)==staged and r8.inventory(live)==normal
    for root in (live,death,respawn):
        now=r8.inventory(root);mutable={"mundos/01-fome/mundo.dvxl"}
        assert set(now)==set(staged)|{"jogo.log","configuracoes.cfg","audio.cfg"}
        assert all(now[k]==v for k,v in staged.items() if k not in mutable)
        assert r8.dirs(root)==r8.dirs(stage)
    print("FOME_PHYSICAL_FINAL_OK easy_floor=2 normal_floor=1 hard_native_deaths=2 death_save=1 physical_respawn=1 cold_after_death=2 seven_native_saves=7 exact_other_five=1 readers_each=2 pristine_exact=1 no_package=1",flush=True)

if __name__=="__main__":
    assert len(sys.argv)==11
    main(*(Path(x).resolve() for x in sys.argv[1:10]),sys.argv[10])
