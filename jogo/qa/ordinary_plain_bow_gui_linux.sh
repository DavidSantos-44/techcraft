#!/usr/bin/env bash
set -euo pipefail
root="$1"
log="$root/jogo.log"
save="$root/mundos/qa-arco-comum/mundo.dvxl"
before=$(sha256sum "$save" | cut -d' ' -f1)
openbox >/dev/null 2>&1 & wm=$!
(cd "$root"; exec ./techcraft-plain-bow-qa --techcraft-qa-ordinary-plain-bow-room) >"$RUNNER_TEMP/obp-gui-linux.stdout" 2>&1 & pid=$!
cleanup(){ if kill -0 "$pid" 2>/dev/null; then kill "$pid" || true; wait "$pid" || true; fi; kill "$wm" 2>/dev/null || true; test ! -f "$log" || tail -50 "$log"; }
trap cleanup EXIT
wait_log(){ local pattern="$1" count="${2:-1}" end=$((SECONDS+240)); while (( SECONDS<end )); do
  kill -0 "$pid" 2>/dev/null || { echo "process exited waiting $pattern"; return 1; }
  if [[ -f "$log" ]] && [[ $(grep -Fc "$pattern" "$log" || true) -ge $count ]]; then return 0; fi
  sleep .3
done; echo "timeout $pattern"; return 1; }
key(){ xdotool key "$1"; sleep .5; }
wait_log 'gpu: primeiro frame apresentado'
wait_log 'ORDINARY_PLAIN_BOW_TITLE_PRESENT_OK'
win=$(xdotool search --onlyvisible --pid "$pid" --name 'TechCraft' | tail -1)
test -n "$win"; xdotool windowactivate --sync "$win"; test "$(xdotool getwindowfocus)" = "$win"
key Return; key Return
wait_log 'ORDINARY_PLAIN_BOW_MENU_OPEN_OK owned=0 world=1'; wait_log 'ORDINARY_PLAIN_BOW_PLAY_PRESENT_OK'
xdotool mousedown 3
if ! wait_log 'ORDINARY_PLAIN_BOW_CHARGED_OK'; then xdotool mouseup 3; exit 1; fi
xdotool mouseup 3
wait_log 'ORDINARY_PLAIN_BOW_RELEASE_OK'; wait_log 'ORDINARY_PLAIN_BOW_EMBED_OK'
key Escape; wait_log 'ORDINARY_PLAIN_BOW_PAUSE_PRESENT_OK'; key Down; key Down; key Return
wait_log 'ORDINARY_PLAIN_BOW_SAVE_TITLE_OK'; wait_log 'ORDINARY_PLAIN_BOW_TITLE_PRESENT_OK' 2
test "$(sha256sum "$save" | cut -d' ' -f1)" != "$before"
key Return; key Return
wait_log 'ORDINARY_PLAIN_BOW_MENU_OPEN_OK owned=1 world=1'; wait_log 'ORDINARY_PLAIN_BOW_PLAY_PRESENT_OK' 2
key Escape; wait_log 'ORDINARY_PLAIN_BOW_PAUSE_PRESENT_OK' 2; key Down; key Down; key Return
wait_log 'ORDINARY_PLAIN_BOW_SAVE_TITLE_OK' 2; wait_log 'ORDINARY_PLAIN_BOW_TITLE_PRESENT_OK' 3
xdotool key alt+F4
for i in $(seq 1 180); do if ! kill -0 "$pid" 2>/dev/null; then break; fi; sleep .5; done
! kill -0 "$pid" 2>/dev/null
wait "$pid"
echo ORDINARY_PLAIN_BOW_LINUX_GUI_OK first_frame=1 actual_menu=1 actual_right_hold_charge_release=1 actual_wall=1 actual_pause_save_title=2 cold_visible_row=1 clean_exit=1
