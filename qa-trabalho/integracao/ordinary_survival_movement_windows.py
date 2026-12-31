"""Ordinary physical Pacifico/Nado QA on independently proven R8.
Only actual foreground desktop, native keys, native save and cold readers.
No world writes except exact native game actions and disposable byte-copy evidence.
"""
import ctypes,hashlib,json,os,re,struct,subprocess,sys,time,zlib
from pathlib import Path
import ordinary_survival_physical_windows as r8
import ordinary_magma_physical_pixels as pixels
import ordinary_movement_x_pixels as movement

PAC="02-pacifico";NADO="03-nado"
ROW={s:next(r for r in r8.ROWS if r["slug"]==s) for s in (PAC,NADO)}
W=0x57;SHIFT=0xA0;F3=0x72;F5=0x74
SCAN={W:0x11,SHIFT:0x2A}
NO_KEYS=(0x20,0xA2,0xA3,0xA1,0x41,0x53,0x44) # Space, Ctrl, other Shift, A/S/D.
class Held:
    def __init__(self,h):
        self.h=h;self.down=set()
    def emit(self,vk,up):
        scan=SCAN[vk]
        assert r8.u.MapVirtualKeyW(vk,4)==scan
        assert r8.u.MapVirtualKeyW(scan,3)==vk
        i=r8.INPUT();i.type=1;i.union.ki=r8.KEYBDINPUT(0,scan,8|(2 if up else 0),0,0)
        assert r8.u.SendInput(1,ctypes.byref(i),ctypes.sizeof(i))==1
    def ack(self,vk,value):
        deadline=time.monotonic()+.35
        while bool(r8.u.GetAsyncKeyState(vk)&0x8000)!=value:
            assert time.monotonic()<deadline,("native held acknowledgement",vk,value)
            time.sleep(.008)
        assert r8.u.GetForegroundWindow()==self.h
        print(f"MOVEMENT_PHYSICAL_HELD_ACK vk={vk} scan={SCAN[vk]:x} down={int(value)} foreground=1",flush=True)
    def press(self,vk):
        assert r8.u.GetForegroundWindow()==self.h and vk not in self.down
        assert not r8.u.GetAsyncKeyState(vk)&0x8000
        self.emit(vk,False);self.down.add(vk);self.ack(vk,True)
    def release(self,vk):
        assert vk in self.down
        self.emit(vk,True);self.down.remove(vk);self.ack(vk,False)
    def verify(self):
        assert r8.u.GetForegroundWindow()==self.h
        assert all(bool(r8.u.GetAsyncKeyState(vk)&0x8000)==(vk in self.down) for vk in SCAN)
        assert all(not r8.u.GetAsyncKeyState(vk)&0x8000 for vk in NO_KEYS)
    def cleanup(self):
        # Release only this harness's injected keys even after foreground loss.
        for vk in (W,SHIFT):
            if vk in self.down:
                self.emit(vk,True);self.down.remove(vk)
        assert all(not r8.u.GetAsyncKeyState(vk)&0x8000 for vk in SCAN)

def rgba_png(frame):
    # Actual same RGB capture, no re-capture or synthetic status data.
    rgb=bytearray(len(frame.bgra)//4*3)
    rgb[0::3]=frame.bgra[2::4];rgb[1::3]=frame.bgra[1::4];rgb[2::3]=frame.bgra[0::4]
    w,h=frame.size
    def chunk(tag,data):
        return struct.pack(">I",len(data))+tag+data+struct.pack(">I",zlib.crc32(tag+data)&0xffffffff)
    scan=b"".join(b"\0"+rgb[i:i+3*w] for i in range(0,len(rgb),3*w))
    png=b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",w,h,8,2,0,0,0))+chunk(b"IDAT",zlib.compress(scan,6))+chunk(b"IEND",b"")
    return png,hashlib.sha256(rgb).hexdigest()

def read_geometries(hpdir,xdir):
    # All exact independent current/c1 payloads and pins admitted before
    # launching any physical process, so no geometry parsing in held loops.
    result={}
    assert set(pixels.PIN)==set(movement.LIVE_X_PINS)
    for w,h in pixels.PIN:
        a=r8.plain(hpdir/f"current-{w}x{h}.txt").read_bytes()
        b=r8.plain(hpdir/f"c1-{w}x{h}.txt").read_bytes();assert a==b
        c=r8.plain(xdir/f"current-{w}x{h}.txt").read_bytes()
        d=r8.plain(xdir/f"c1-{w}x{h}.txt").read_bytes();assert c==d
        result[(w,h)]=(pixels.parse_geometry(a,(w,h)),movement.parse_live_geometry(c,(w,h)))
    print("MOVEMENT_PHYSICAL_GEOMETRY_PREOPEN_OK exact_current_c1_pairs=12 pinned=12 no_screen=1",flush=True)
    return result

class Observer:
    def __init__(self,h,pid,geometries,out,tag):
        self.h=h;self.pid=pid;self.g=geometries;self.out=out;self.tag=tag
        self.seq=0;self.last=None;self.extent=None;self.pending=[]
    def capture(self,with_x):
        f=pixels.capture_foreground(self.h,self.pid);self.seq+=1;self.last=(self.seq,f)
        if self.extent is None:self.extent=f.rect
        assert f.rect==self.extent
        hpgeo,xgeo=self.g[f.size]
        health=pixels.observe_normal_health(hpgeo,f,same_frame_f3=False)
        assert health.hp>0 # No zero/absent/creative interpretation.
        pos=movement.observe_x(xgeo,f) if with_x else None
        return (pos.tenths if pos is not None else None,health.hp,self.seq,f)
    def persist(self,sample,label):
        # Queue immutable actual captures, compress only after the native
        # SaveTitle receipt so PNG I/O cannot consume submersion air.
        assert len(self.pending)<8
        self.pending.append((sample,label))
    def flush_evidence(self):
        for (x,hp,seq,f),label in self.pending:
            png,rgb_sha=rgba_png(f);path=self.out/f"{self.tag}-{label}-{seq}.png"
            r8.write(path,png)
            print(f"MOVEMENT_PHYSICAL_SAMPLE label={self.tag}-{label} sequence={seq} displayed_x={x if x is not None else 'na'} hp={hp} bgra_sha={f.digest} rgb_sha={rgb_sha} png_sha={r8.sha(path)} actual_desktop=1",flush=True)
        self.pending.clear()
    def passive(self,deadline,wanted_x,hp_min,hp_max,with_x):
        # No repeated input. F3 enabled only once by caller after positive
        # ordinary Playing HUD. All refusals remain refusals.
        for _ in range(24):
            assert time.monotonic()<deadline,"bounded ready observation timed out"
            try:
                s=self.capture(with_x)
                if (wanted_x is None or s[0]==wanted_x) and hp_min<=s[1]<=hp_max:
                    return s
            except pixels.Refusal:
                pass
            time.sleep(.025)
        raise AssertionError(("native Playing/F3/HP observation unavailable",wanted_x,hp_min,hp_max))
    def refuse_evidence(self):
        if self.last is None:return
        seq,f=self.last
        png,rgb=rgba_png(f)
        target=self.out/"movement-small";target.mkdir(exist_ok=True)
        path=target/f"{self.tag}-last-refusal-{seq}.png"
        if not path.exists():
            assert len(png)<8*1024*1024
            r8.write(path,png)
            r8.write(target/f"{self.tag}-last-refusal-{seq}.txt",f"sequence={seq} bgra_sha={f.digest} rgb_sha={rgb} png_sha={r8.sha(path)} extent={f.rect}\n".encode("ascii"))

def move(held,obs,start,low,high,deadline,hp_lo,hp_hi):
    # Stop on the FIRST admitted displayed-X sample in the bounded target
    # corridor. No wall-clock distance estimate, no repeat movement keys.
    held.verify();assert held.down==set()
    assert time.monotonic()<deadline
    prev=start;prev_hp=hp_lo;trace=[];terminal=None
    try:
        held.press(SHIFT);held.press(W)
        while True:
            assert time.monotonic()<deadline,"bounded held movement timed out"
            held.verify();assert held.down=={W,SHIFT}
            s=obs.capture(True)
            assert prev_hp<=s[1]<=hp_hi and prev<=s[0]<=high,("unexpected actual X/HP in held move",prev,s[:3],high)
            trace.append((s[0],s[1],s[2]))
            assert len(trace)<=240
            prev=s[0];prev_hp=s[1]
            if s[0]>=low:
                terminal=s;break
            time.sleep(.012)
    finally:
        # No extra capture, logging or redirection while still moving.
        try:
            if W in held.down:held.release(W)
        finally:
            if SHIFT in held.down:held.release(SHIFT)
    assert terminal is not None and terminal[0]>start and any(x>start for x,_,_ in trace)
    held.verify();assert not held.down
    obs.persist(terminal,"held-stop")
    print(f"MOVEMENT_PHYSICAL_HELD_TRACE start={start} displayed_stop={terminal[0]} samples={len(trace)} x_hp_sequence={trace}",flush=True)
    # Physical release is witnessed twice by exact native display. The
    # native archive independently proves the real unrounded position.
    stable=[]
    for _ in range(2):
        assert time.monotonic()<deadline
        held.verify();s=obs.capture(True)
        assert terminal[0]<=s[0]<=high and terminal[1]<=s[1]<=hp_hi
        if stable:assert s[0]==stable[-1][0] and s[1]>=stable[-1][1]
        stable.append(s);time.sleep(.04)
    for i,s in enumerate(stable):obs.persist(s,f"released-{i}")
    print(f"MOVEMENT_PHYSICAL_MOVE_OK initial={start} held_stop={terminal[0]} released={stable[-1][0]} two_foreground_stable=1 physical_w_shift=1 no_vertical_keys=1",flush=True)
    return stable[-1]

def observe_worlds_passive(p,h,out,label):
    # Same R8 exact six-card and gold-diamond predicate. Fome R2 actual
    # accepted after its initial six-observation budget, not a new input.
    start=time.monotonic();attempts=[]
    for attempt in range(32):
        assert p.poll() is None and r8.u.GetForegroundWindow()==h
        path=out/f"{label}-worlds-ready-{attempt}.png"
        digest,selected=r8.screenshot(h,path,menu=True,readiness=True)
        assert p.poll() is None and r8.u.GetForegroundWindow()==h
        attempts.append((path,digest))
        print(f"MOVEMENT_PHYSICAL_WORLDS_PASSIVE phase={label} attempt={attempt} selected={selected} elapsed_s={time.monotonic()-start:.3f} sha={digest}",flush=True)
        if selected is not None:
            print(f"COMPOSITE_PHYSICAL_WORLDS_READY selected={selected} six_cards_exact=1 gold_diamond=1 sha={digest} attempt={attempt}",flush=True)
            return
        time.sleep(.5)
    dest=out/"movement-small";dest.mkdir(exist_ok=True)
    title=max(out.glob(label+"-before-play-title-*.png"),key=lambda x:int(x.stem.rsplit("-",1)[1]))
    picked=[(title,r8.sha(title)),attempts[0],attempts[31]]
    total=0;rows=[]
    for src,digest in picked:
        assert r8.sha(src)==digest;total+=src.stat().st_size;r8.copy(src,dest/src.name)
        assert r8.sha(dest/src.name)==digest;rows.append(f"{src.name} {digest}")
    assert total<24*1024*1024
    r8.write(dest/f"{label}-worlds-sha256.txt",("\n".join(rows)+"\n").encode("ascii"))
    raise AssertionError("actual six-card menu not proved; no more input")

def enter(p,h,root,row,stdout,out,label,on,off,env):
    before=r8.save_map(root);offset=len(r8.read(stdout))
    path=root/"mundos"/row["slug"]/"mundo.dvxl"
    r8.observe_title(h,out,label+"-before-play",0)
    r8.physical_play_enter_once(h);observe_worlds_passive(p,h,out,label)
    order=r8.native_order(root,on,env,out,label+"-current")
    prior=r8.native_order(root,off,env,out,label+"-c1");assert order==prior
    rank=order.index(row)
    _,selected=r8.screenshot(h,out/(label+"-menu-before.png"),menu=True)
    if selected!=rank:r8.click_world_row(h,rank)
    _,selected=r8.screenshot(h,out/(label+"-menu-confirm.png"),menu=True,readiness=True)
    assert selected==rank
    assert r8.native_order(root,on,env,out,label+"-confirm")==order
    print(f"MOVEMENT_PHYSICAL_WORLD_SELECTED slug={row['slug']} rank={rank} native_current_c1_order=1 actual_card=1",flush=True)
    r8.key(h,13);r8.wait_path(p,stdout,"Mundo carregado de ",path,offset)
    loaded=time.monotonic()
    assert r8.save_map(root)==before
    return path,before,loaded

def wait_checkpoint(p,h,stdout,path,offset,deadline):
    # Same exact native path/death predicate as R8, but a tight time bound
    # for this live (possibly submerged) checkpoint. No repeated key.
    marker="Mundo e jogador salvos em "
    while time.monotonic()<deadline:
        assert p.poll() is None and r8.u.GetForegroundWindow()==h
        tail=r8.read(stdout)[offset:]
        assert "Você morreu." not in tail
        for line in tail.splitlines():
            if marker in line:
                q=Path(line.split(marker,1)[1].strip())
                if not q.is_absolute():q=path.parents[2]/q
                assert q.resolve()==path.resolve()
                return
        time.sleep(.02)
    raise AssertionError("bounded actual F5 receipt timed out; no more input")

def expected_paths(raw,root,slug,nsave):
    # Preserve exact native terminal/log policy, adapting only explicit
    # expected load/F5/SaveTitle counts for one physical room.
    dest=(root/"mundos"/slug/"mundo.dvxl").resolve()
    wanted=["Mundo carregado de "]+["Mundo e jogador salvos em "]*nsave
    actual=[]
    for line in r8.diagnostic_lines(raw):
        for marker in ("Mundo carregado de ","Mundo e jogador salvos em "):
            if line.startswith(marker):
                q=Path(line[len(marker):].strip());assert (q if q.is_absolute() else root/q).resolve()==dest
                actual.append(marker)
    assert actual==wanted,(actual,wanted)

def read_actual(pristine,root,slug,phase,checkpoint,on,off,env,out,tag):
    before=r8.inventory(root);pr=r8.inventory(pristine);cp=r8.sha(checkpoint)
    a=r8.native_read(on,["case",pristine,root,slug,phase,checkpoint],env)
    b=r8.native_read(off,["case",pristine,root,slug,phase,checkpoint],env)
    r8.write(out/(tag+"-current-reader.log"),a.encode("utf-8"))
    r8.write(out/(tag+"-c1-reader.log"),b.encode("utf-8"))
    assert a==b and r8.inventory(root)==before and r8.inventory(pristine)==pr and r8.sha(checkpoint)==cp
    lines=a.splitlines()
    assert len(lines)==1 and lines[0].startswith(f"MOVEMENT_PHYSICAL_ARCHIVE_OK slug={slug} phase={phase} ")
    print(lines[0],flush=True)
    return dict(v.split("=",1) for v in lines[0].split()[1:])

def session(pristine,root,slug,phase,out,env,on,off,mo,mf,geo,prior=None):
    cold=phase=="cold";tag=slug+"-"+phase
    stdout=out/(tag+"-stdout.log");log=root/"jogo.log";exe=root/r8.EXE;digest=r8.sha(exe)
    dest=root/"mundos"/slug/"mundo.dvxl"
    checkpoint=out/(tag+"-checkpoint.dvxl")
    if cold:
        assert prior is not None
        # The actual previous SaveTitle archive, copied without edits.
        assert r8.sha(dest)==prior["save_sha"]
        if slug==NADO:assert float(prior["receipt"]["air"])>=5., "insufficient proved cold air reserve"
        r8.copy(dest,checkpoint)
    if log.exists():log.rename(out/(tag+"-prior-game.log"))
    with stdout.open("xb") as f:
        p=subprocess.Popen(["cmd.exe","/d","/c",r8.CMD],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
        held=obs=None
        try:
            r8.wait(p,lambda:"SURV_PHYSICAL_LAUNCHER_OK exact_root=1 updater_off=1" in r8.read(stdout),60)
            r8.wait(p,lambda:"primeiro frame apresentado" in r8.read(log),240)
            pid=r8.wait(p,lambda:r8.child(exe,p.pid),90);h=r8.wait(p,lambda:r8.hwnd_for(pid),90);r8.focus(h)
            held=Held(h);r8.observe_title(h,out,tag+"-initial",0)
            r8.set_difficulty(h,root,on,env,out,tag+"-mode","pacifico" if slug==PAC else "normal")
            path,before,loaded=enter(p,h,root,ROW[slug],stdout,out,tag,on,off,env)
            assert path==dest
            # Absolute wall bounds are refusal limits, never converted to
            # native ticks or distance. Actual archives prove air and time.
            deadline=loaded+(3.5 if slug==NADO and cold else 8. if slug==NADO else 20.)
            obs=Observer(h,pid,geo,out,tag)
            hpmin=int(float(prior["receipt"]["health"])) if cold else 9 if slug==PAC else 20
            live=obs.passive(min(deadline,time.monotonic()+2.5),None,hpmin,20,False)
            obs.persist(live,"playing")
            held.verify();r8.key(h,F3)
            start=prior["displayed"] if cold else 85 if slug==PAC else 45
            initial=obs.passive(min(deadline,time.monotonic()+2.5),start,hpmin,20,True)
            obs.persist(initial,"debug-initial")
            held.verify()
            if not cold:
                low,high=(111,119) if slug==PAC else (90,104)
                s=move(held,obs,start,low,high,min(deadline-.9,time.monotonic()+5.),initial[1],20)
                if slug==PAC and s[1]<10:
                    s=obs.passive(deadline-.9,s[0],10,20,True);obs.persist(s,"healed")
                held.verify();assert not held.down and time.monotonic()<deadline-.65
                # Real F5 is Playing-only save_game. Actual checkpoint bytes
                # are read only after the clean process closes, not injected.
                offset=len(r8.read(stdout));r8.key(h,F5)
                wait_checkpoint(p,h,stdout,path,offset,deadline-.15)
                after_f5=r8.save_map(root)
                assert after_f5[slug]!=before[slug] and all(v==before[k] for k,v in after_f5.items() if k!=slug)
                r8.copy(path,checkpoint)
                assert r8.sha(checkpoint)==after_f5[slug]
                print(f"MOVEMENT_PHYSICAL_F5_OK slug={slug} physical_key=1 exact_save_path=1 other_saves=5 checkpoint_sha={r8.sha(checkpoint)}",flush=True)
            else:s=initial
            held.verify();assert not held.down
            assert time.monotonic()<deadline,"bounded pre-pause timing refusal"
            offset=len(r8.read(stdout));r8.observed_save_title(p,h,stdout,path,offset,out,tag)
            r8.observe_title(h,out,tag+"-saved-title",0)
            after=r8.save_map(root)
            assert after[slug]!=before[slug] and all(v==before[k] for k,v in after.items() if k!=slug)
            assert after[slug]!=r8.sha(checkpoint)
            obs.flush_evidence()
            pre_game=log.read_bytes();pre_stdout=stdout.read_bytes()
            r8.write(out/(tag+"-preclose-game.log"),pre_game);r8.write(out/(tag+"-preclose-stdout.log"),pre_stdout)
            r8.preclose_guard(pre_game);r8.preclose_guard(pre_stdout);expected_paths(pre_stdout,root,slug,1 if cold else 2)
            assert p.poll() is None and r8.u.GetForegroundWindow()==h and r8.child(exe,p.pid)==pid
            assert r8.u.PostMessageW(h,0x0010,0,0);p.wait(timeout=45);assert p.returncode==0
        except Exception:
            if held is not None:held.cleanup()
            # On refusal release only injected keys and end the isolated
            # failed process before any image compression or other dwell.
            if p.poll() is None:
                subprocess.run(["taskkill","/PID",str(p.pid),"/T","/F"],capture_output=True);p.wait(timeout=20)
            if obs is not None:obs.refuse_evidence()
            print("MOVEMENT_PHYSICAL_FAILED_STDOUT\n"+r8.read(stdout),flush=True)
            print("MOVEMENT_PHYSICAL_FAILED_GAME_LOG\n"+r8.read(log),flush=True)
            raise
        finally:
            if held is not None:held.cleanup()
            if p.poll() is None:
                subprocess.run(["taskkill","/PID",str(p.pid),"/T","/F"],capture_output=True);p.wait(timeout=20)
            if log.is_file():r8.copy(log,out/(tag+"-game.log"))
    dropped=r8.verify_shutdown_pair(pre_game,log.read_bytes(),pre_stdout,stdout.read_bytes())
    assert p.returncode==0 and r8.save_map(root)==after and r8.sha(exe)==digest
    receipt=read_actual(pristine,root,slug,phase,checkpoint,mo,mf,env,out,tag)
    assert abs(float(receipt["x"])-s[0]/10.)<=.051
    assert abs(float(receipt["checkpoint_x"])-s[0]/10.)<=.051
    assert float(receipt["health"])>=s[1]
    if cold:
        assert float(receipt["x"])==float(prior["receipt"]["x"]) and int(receipt["ticks"])>int(prior["receipt"]["ticks"])
    print(f"MOVEMENT_PHYSICAL_PROCESS_OK slug={slug} phase={phase} clean_exit0=1 native_terminal_dropped={int(dropped)} actual_save_title=1 other_saves=5 native_readers=2 displayed_vs_archive=1",flush=True)
    return {"receipt":receipt,"displayed":s[0],"save_sha":after[slug]}

def main(pristine,manifest,release,launcher,work,on,off,mo,mf,hpdir,xdir,source):
    assert os.name=="nt";work.mkdir();out=work/"evidence";out.mkdir()
    geo=read_geometries(hpdir,xdir)
    env=r8.clean_env(work);r8.shutdown_policy_self_test()
    initial=r8.inventory(pristine)
    staged=r8.stage(pristine,manifest,release,launcher,work,source)
    staged_before=r8.inventory(staged)
    guard=work/"guard";r8.copytree_exact(staged,guard);r8.guard_negatives(guard,out,env)
    for slug in (PAC,NADO):
        root=work/slug;r8.copytree_exact(staged,root)
        first=session(pristine,root,slug,"movement",out,env,on,off,mo,mf,geo)
        cold=session(pristine,root,slug,"cold",out,env,on,off,mo,mf,geo,first)
        assert int(cold["receipt"]["ticks"])>int(first["receipt"]["ticks"])
        now=r8.inventory(root);mutable=f"mundos/{slug}/mundo.dvxl"
        assert set(now)==set(staged_before)|{"jogo.log","configuracoes.cfg","audio.cfg"}
        assert all(now[k]==v for k,v in staged_before.items() if k!=mutable)
        assert r8.dirs(root)==r8.dirs(staged)
    assert r8.inventory(pristine)==initial and r8.inventory(staged)==staged_before and r8.inventory(guard)==staged_before
    print("MOVEMENT_PHYSICAL_FINAL_OK rooms=2 actual_physical_sprints=2 actual_f5=2 actual_save_title=4 cold=2 native_readers=8 exact_other_saves=5 each pristine_exact=1 no_screen_or_fps_user_claim=1",flush=True)

if __name__=="__main__":
    assert len(sys.argv)==13
    main(*(Path(x).resolve() for x in sys.argv[1:12]),sys.argv[12])
