# Disposable D-Bus, virtual X display, audio and settings only.
set -eu
test -f /fixtures/wayland.sh && test -f /out/sona-linux-x64 || exit 2
export LANG=C.UTF-8
export XDG_RUNTIME_DIR="$HOME/run"
mkdir -p "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
export LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1
# Xvfb and PulseAudio run inside an isolated offline container, with no host devices.
pulseaudio --start --exit-idle-time=-1
pactl load-module module-null-sink sink_name=voice rate=44100
pactl set-default-sink voice
pactl set-default-source voice.monitor
pactl get-default-source
echo 'pcm.!default { type pulse }' > "$HOME/.asoundrc"
dir="$HOME/.local/share/local.sona.dictation"
mkdir -p "$dir"
cp -R /fixtures/models "$dir"/
cp /out/sona-linux-x64 "$HOME/sona"
chmod +x "$HOME/sona"
ldd ./sona | grep 'not found' && exit 1 || true
if command -v sway >/dev/null;then
  echo 'output * resolution 1280x720' > /tmp/sway.conf
  WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 sway --unsupported-gpu -c /tmp/sway.conf >/tmp/sway.log 2>&1 &
  sleep 1
  export WAYLAND_DISPLAY="$(ls "$XDG_RUNTIME_DIR" | grep -E '^wayland-[0-9]+$' | head -1)"
  test -n "$WAYLAND_DISPLAY" || { cat /tmp/sway.log;exit 4; }
  printf 'wayland-before' | wl-copy --type 'text/plain;charset=utf-8'
  wl-paste -n | grep wayland-before
fi
cc /fixtures/mock-portal.c -o portal $(pkg-config --cflags --libs gio-2.0)
./portal > /tmp/portal.log &
trap 'cat /tmp/portal.log' EXIT
openbox >/tmp/openbox.log 2>&1 &
sleep 1
echo '{"lang":"ru","show_tray":false,"onboarded":true}' > "$dir/settings.json"
XDG_SESSION_TYPE=wayland GDK_BACKEND=x11 ./sona &
pid=$!
for n in $(seq 1 36);do
  if grep -q '"main":true' "$dir/status.json" 2>/dev/null && grep -q '"model":true' "$dir/status.json";then break;fi
  kill -0 "$pid"
  sleep .5
done
cat "$dir/status.json"
w=$(xdotool search --onlyvisible --name '^Sona$'|head -1)
sleep .8
xdotool windowactivate "$w"
xdotool mousemove --window "$w" 854 34 click 1
sleep .8
xdotool key --delay 100 Tab Tab Tab Tab Tab Tab Return
sleep 1
grep -q '"wayland_paste":true' "$dir/settings.json"
if grep -q 'Call Start' /tmp/portal.log;then exit 5;fi
test -z "$(pactl list short source-outputs)"
echo -n test-keyboard-old > "$dir/keyboard.restore"
xdotool key Escape
sleep .3
xdotool mousemove --window "$w" 29 34 click 1
printf "clipboard-before" | xclip -in -selection clipboard
for n in $(seq 1 35); do
  if grep -q 'Signal Activated' /tmp/portal.log; then break; fi
  sleep .5
done
sleep 1
test -n "$(pactl list short source-outputs)"
paplay /fixtures/voice.wav
for n in $(seq 1 50);do
  if grep -q 'Keyboard 29 0' /tmp/portal.log;then break;fi
  sleep .5
done
sleep 1
test -z "$(pactl list short source-outputs)"
test "$(grep -c 'Call Close' /tmp/portal.log)" = 1
grep 'Call SelectDevices.*test-keyboard-old' /tmp/portal.log
test "$(cat "$dir/keyboard.restore")" = test-keyboard-next
test "$(stat -c %a "$dir/keyboard.restore")" = 600
grep -q 'завтра' "$dir"/history/*.json
test "$(find "$dir/history" -name '*.json'|wc -l)" -eq 1
test "$(grep Keyboard /tmp/portal.log | cut -d' ' -f2- | tr '\n' ' ')" = "29 1 47 1 47 0 29 0 "
xclip -o -selection clipboard | grep clipboard-before
if test -n "${WAYLAND_DISPLAY:-}";then
  wl-paste -n | grep wayland-before
  grep -q 'Client read transcript' /tmp/portal.log
fi
if xdotool search --onlyvisible --name '^Sona$';then exit 3;fi
# A normal history copy must outlive the 450 ms temporary-paste window.
GDK_BACKEND=x11 ./sona
sleep 1
xdotool windowactivate "$w"
xdotool mousemove --window "$w" 756 309 sleep .3 click 1
sleep 1
if test -n "${WAYLAND_DISPLAY:-}";then
  wl-paste -n | grep 'завтра'
  xclip -o -selection clipboard | grep clipboard-before
else
  xclip -o -selection clipboard | grep 'завтра'
fi
test "$(grep -c 'Call Start' /tmp/portal.log)" = 1
test -z "$(pactl list short source-outputs)"
echo 'Wayland keyboard-only access, repeat, transcript, Ctrl+V, clipboard and focus OK'
