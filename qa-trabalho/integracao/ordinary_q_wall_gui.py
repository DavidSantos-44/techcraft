"""Disposable native event driver. No game state injection or timing override."""
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import threading
import time

MARKER = b"TECHCRAFT ORDINARY Q WALL DISPOSABLE 1\n"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def environment(root):
    env = os.environ.copy()
    for k in list(env):
        if k.startswith("TECHCRAFT_") or k in ("MINECRAFT_HOME", "TC_QW_PHASE", "TC_QW_WITNESS"):
            env.pop(k, None)
    for key in ("TEXTURAS_MINECRAFT", "DADOS_MINECRAFT", "SONS_MINECRAFT", "TECHCRAFT_UPDATE_URL"):
        env[key] = "off"
    env["JOGO_SEM_PAUSA"] = "1"
    home = root / "isolated-home"
    home.mkdir(exist_ok=True)
    for key in ("HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA"):
        env[key] = str(home)
    return env


def binary_from_cargo(log):
    candidates = []
    for line in log.read_text(encoding="utf-8").splitlines():
        try:
            obj = json.loads(line)
        except json.JSONDecodeError:
            continue
        if (obj.get("reason") == "compiler-artifact" and obj.get("executable")
                and obj.get("target", {}).get("name") == "jogo_voxel"
                and "lib" in obj.get("target", {}).get("kind", [])
                and obj.get("profile", {}).get("test")):
            candidates.append(Path(obj["executable"]).resolve())
    assert len(set(candidates)) == 1, candidates
    exe = candidates[0]
    assert exe.is_file()
    return exe


def launch(root, test, phase=None):
    env = environment(root)
    if phase:
        env["TC_QW_PHASE"] = phase
    exe = root / ("observer.exe" if os.name == "nt" else "observer")
    return subprocess.Popen([str(exe), test, "--exact", "--nocapture", "--test-threads=1"],
                            cwd=root, env=env, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")


class Session:
    def __init__(self, proc):
        self.proc = proc
        self.lines = []
        self.cv = threading.Condition()
        self.thread = threading.Thread(target=self.read, daemon=True)
        self.thread.start()

    def read(self):
        for line in self.proc.stdout:
            print(line, end="", flush=True)
            with self.cv:
                self.lines.append(line)
                self.cv.notify_all()
        with self.cv:
            self.cv.notify_all()

    def wait(self, marker, seconds=100):
        deadline = time.monotonic() + seconds
        with self.cv:
            while True:
                if any(marker in line for line in self.lines):
                    return
                if self.proc.poll() is not None and not self.thread.is_alive():
                    raise AssertionError(f"process ended before {marker}: {self.proc.returncode}")
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise AssertionError("native observation timed out: " + marker)
                self.cv.wait(min(remaining, .5))

    def finish(self, seconds=50):
        code = self.proc.wait(timeout=seconds)
        self.thread.join(timeout=10)
        assert code == 0, code
        self.wait("QW_GUI_PROCESS_OK", 1)

    def stop_owned(self):
        # Cleanup is restricted to the exact Popen process created above.
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(timeout=10)
        self.thread.join(timeout=5)


class LinuxKeys:
    def __init__(self, pid):
        self.pid = pid
        found = subprocess.check_output(
            ["xdotool", "search", "--onlyvisible", "--pid", str(pid)], text=True).splitlines()
        matching = [x for x in found
                    if subprocess.check_output(["xdotool", "getwindowname", x], text=True).strip() == "TECHCRAFT"]
        assert len(matching) == 1, matching
        self.h = matching[0]
        assert int(subprocess.check_output(["xdotool", "getwindowpid", self.h], text=True)) == pid
        subprocess.run(["xdotool", "windowactivate", "--sync", self.h], check=True)
        self.focus()
        self.held = set()

    def focus(self):
        assert subprocess.check_output(["xdotool", "getwindowfocus"], text=True).strip() == self.h

    def down(self, key):
        self.focus()
        assert key not in self.held
        subprocess.run(["xdotool", "keydown", key], check=True)
        self.held.add(key)

    def up(self, key):
        self.focus()
        assert key in self.held
        subprocess.run(["xdotool", "keyup", key], check=True)
        self.held.remove(key)

    def tap(self, key):
        self.down(key)
        self.up(key)

    def throw_and_back(self):
        self.focus()
        # Single XTEST command chain, no artificial game callback.
        subprocess.run(["xdotool", "keydown", "q", "keyup", "q", "keydown", "s"], check=True)
        self.held.add("s")

    def cleanup(self):
        if self.held:
            self.focus()
            for key in tuple(self.held):
                self.up(key)


class WindowsKeys:
    VK = {"Return": 0x0D, "Escape": 0x1B, "Down": 0x28, "q": 0x51, "s": 0x53}

    def __init__(self, pid):
        self.pid = pid
        u = ctypes.WinDLL("user32", use_last_error=True)
        self.u = u
        u.GetForegroundWindow.restype = wintypes.HWND
        u.SetForegroundWindow.argtypes = [wintypes.HWND]
        u.IsWindowVisible.argtypes = [wintypes.HWND]
        u.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
        u.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
        u.MapVirtualKeyW.argtypes = [wintypes.UINT, wintypes.UINT]
        u.MapVirtualKeyW.restype = wintypes.UINT
        u.GetAsyncKeyState.argtypes = [ctypes.c_int]
        u.GetAsyncKeyState.restype = ctypes.c_short

        class MOUSEINPUT(ctypes.Structure):
            _fields_ = [("dx", wintypes.LONG), ("dy", wintypes.LONG),
                        ("mouseData", wintypes.DWORD), ("dwFlags", wintypes.DWORD),
                        ("time", wintypes.DWORD), ("extra", ctypes.c_size_t)]

        class KEYBDINPUT(ctypes.Structure):
            _fields_ = [("vk", wintypes.WORD), ("scan", wintypes.WORD),
                        ("flags", wintypes.DWORD), ("time", wintypes.DWORD),
                        ("extra", ctypes.c_size_t)]

        class HARDWAREINPUT(ctypes.Structure):
            _fields_ = [("msg", wintypes.DWORD), ("lo", wintypes.WORD), ("hi", wintypes.WORD)]

        class UNION(ctypes.Union):
            _fields_ = [("mi", MOUSEINPUT), ("ki", KEYBDINPUT), ("hi", HARDWAREINPUT)]

        class INPUT(ctypes.Structure):
            _fields_ = [("type", wintypes.DWORD), ("u", UNION)]

        self.INPUT = INPUT
        self.KEYBDINPUT = KEYBDINPUT
        assert ctypes.sizeof(INPUT) == (40 if ctypes.sizeof(ctypes.c_void_p) == 8 else 28)
        u.SendInput.argtypes = [wintypes.UINT, ctypes.POINTER(INPUT), ctypes.c_int]
        u.SendInput.restype = wintypes.UINT
        found = []
        cb_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

        @cb_type
        def cb(h, unused):
            owner = wintypes.DWORD()
            u.GetWindowThreadProcessId(h, ctypes.byref(owner))
            if owner.value == pid and u.IsWindowVisible(h):
                title = ctypes.create_unicode_buffer(256)
                u.GetWindowTextW(h, title, 256)
                if title.value == "TECHCRAFT":
                    found.append(h)
            return True

        u.EnumWindows.argtypes = [cb_type, wintypes.LPARAM]
        assert u.EnumWindows(cb, 0)
        assert len(found) == 1, found
        self.h = found[0]
        u.SetForegroundWindow(self.h)
        for _ in range(50):
            if u.GetForegroundWindow() == self.h:
                break
            time.sleep(.02)
        self.focus()
        self.held = set()
        for vk in (0x10, 0x11, 0x12):
            assert not (u.GetAsyncKeyState(vk) & 0x8000), "unexpected modifier"

    def focus(self):
        assert self.u.GetForegroundWindow() == self.h, "native window lost foreground"

    def send(self, key, release):
        self.focus()
        vk = self.VK[key]
        raw = self.u.MapVirtualKeyW(vk, 4)
        assert raw and (raw >> 8) in (0, 0xe0)
        # The physical navigation arrow is extended even if Win's mode4
        # reports base 0050. E050 reverse resolution is mandatory.
        physical = raw
        if key == "Down":
            assert raw in (0x0050, 0xe050)
            physical = 0xe050
        assert self.u.MapVirtualKeyW(physical, 3) == vk
        flags = 8 | (1 if physical >> 8 == 0xe0 else 0) | (2 if release else 0)
        if key == "Down":
            assert flags == (11 if release else 9)
        inp = self.INPUT()
        inp.type = 1
        inp.u.ki = self.KEYBDINPUT(0, physical & 255, flags, 0, 0)
        assert self.u.SendInput(1, ctypes.byref(inp), ctypes.sizeof(inp)) == 1
        self.focus()
        for _ in range(30):
            if bool(self.u.GetAsyncKeyState(vk) & 0x8000) != release:
                break
            time.sleep(.002)
        assert bool(self.u.GetAsyncKeyState(vk) & 0x8000) != release
        print("QW_OS_SCAN", key, "raw", hex(raw), "physical", hex(physical), "vk", hex(vk), "flags", flags,
              "wVk=0", "foreground=1", flush=True)

    def down(self, key):
        assert key not in self.held
        assert not (self.u.GetAsyncKeyState(self.VK[key]) & 0x8000)
        self.send(key, False)
        self.held.add(key)

    def up(self, key):
        assert key in self.held
        self.send(key, True)
        self.held.remove(key)

    def tap(self, key):
        self.down(key)
        self.up(key)

    def throw_and_back(self):
        self.tap("q")
        self.down("s")

    def cleanup(self):
        if self.held:
            self.focus()
            for key in tuple(self.held):
                self.up(key)


def menu(session, keys, cold=False):
    session.wait("QW_TITLE_READY")
    keys.tap("Return")
    session.wait("QW_WORLDS")
    keys.tap("Return")
    session.wait("QW_COLD_OK" if cold else "QW_PLAY_READY")


def nav_down(session, keys, screen, before):
    keys.tap("Down")
    session.wait(f"QW_NAV_{screen}_PRESS from={before} to={before+1}")
    session.wait(f"QW_NAV_{screen}_RELEASE selected={before+1}")


def sole_save(root):
    paths = list((root / "mundos").glob("*/mundo.dvxl"))
    assert len(paths) == 1, paths
    return paths[0]


def main():
    cargo_log, witness = map(lambda s: Path(s).resolve(), sys.argv[1:3])
    assert not witness.exists()
    source_exe = binary_from_cargo(cargo_log)
    scratch_root = Path(os.environ["RUNNER_TEMP"]).resolve()
    assert scratch_root in witness.parents
    manager = None
    if os.name != "nt":
        manager = subprocess.Popen(["openbox"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        with tempfile.TemporaryDirectory(prefix="q-wall-observer-", dir=scratch_root) as temp:
            temp = Path(temp)
            pristine = temp / "pristine"
            pristine.mkdir()
            exe_name = "observer.exe" if os.name == "nt" else "observer"
            shutil.copy2(source_exe, pristine / exe_name)
            assert digest(source_exe) == digest(pristine / exe_name)
            (pristine / "q-wall-disposable.txt").write_bytes(MARKER)
            (pristine / "atualizador.txt").write_bytes(b"off\n")
            author = launch(pristine, "render::ordinary_q_wall_test::ordinary_q_wall_author")
            text, _ = author.communicate(timeout=120)
            print(text, flush=True)
            assert author.returncode == 0 and "QW_AUTHOR_OK" in text
            original = sole_save(pristine)
            original_digest = digest(original)
            live = temp / "live"
            shutil.copytree(pristine, live)
            assert digest(sole_save(live)) == original_digest
            s = Session(launch(live, "render::ordinary_q_wall_test::ordinary_q_wall_native_gui", "throw"))
            keys = None
            try:
                s.wait("QW_TITLE_READY")
                keys = (WindowsKeys if os.name == "nt" else LinuxKeys)(s.proc.pid)
                menu(s, keys)
                keys.throw_and_back()
                s.wait("QW_Q_RECEIPT", 30)
                s.wait("QW_BACKED", 40)
                keys.up("s")
                s.wait("QW_FIRST_PENETRATION", 40)
                s.wait("QW_LANDED", 80)
                keys.tap("Escape")
                s.wait("QW_PAUSED")
                nav_down(s, keys, "PAUSE", 0)
                nav_down(s, keys, "PAUSE", 1)
                keys.tap("Return")
                s.wait("QW_SAVE_TITLE_OK")
                assert digest(original) == original_digest
                landed_digest = digest(sole_save(live))
                assert landed_digest != original_digest
                assert (live / "q-wall-landing.txt").is_file()
                # Actual title menu Quit; no silent exit during the first run.
                for before in range(3):
                    nav_down(s, keys, "TITLE", before)
                keys.tap("Return")
                s.finish()
            finally:
                if keys and keys.held:
                    keys.cleanup()
                s.stop_owned()
            c = Session(launch(live, "render::ordinary_q_wall_test::ordinary_q_wall_native_gui", "cold"))
            keys = None
            try:
                c.wait("QW_TITLE_READY")
                keys = (WindowsKeys if os.name == "nt" else LinuxKeys)(c.proc.pid)
                menu(c, keys, True)
                c.finish()
                assert digest(sole_save(live)) == landed_digest
            finally:
                if keys and keys.held:
                    keys.cleanup()
                c.stop_owned()
            assert digest(original) == original_digest
            witness.mkdir()
            shutil.copy2(original, witness / "pristine.dvxl")
            shutil.copy2(sole_save(live), witness / "landed.dvxl")
            shutil.copy2(live / "q-wall-landing.txt", witness / "q-wall-landing.txt")
            (witness / "q-wall-disposable.txt").write_bytes(MARKER)
            assert digest(witness / "pristine.dvxl") == original_digest
            assert digest(witness / "landed.dvxl") == landed_digest
            print("QW_OS_NATIVE_OK actual_q=1 real_save_title=1 fresh_cold=1 pristine_sha="+original_digest+
                  " landed_sha="+landed_digest, flush=True)
    finally:
        if manager:
            manager.terminate()
            manager.wait(timeout=10)


if __name__ == "__main__":
    main()
