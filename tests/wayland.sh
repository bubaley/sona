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
xdotool key --delay 100 Tab Tab Tab Tab Tab Return
sleep 1
grep 'Call Start' /tmp/portal.log
xdotool key Escape
sleep .3
xdotool mousemove --window "$w" 29 34 click 1
printf "clipboard-before" | xclip -in -selection clipboard
for n in $(seq 1 35); do
  if grep -q 'Signal Activated' /tmp/portal.log; then break; fi
  sleep .5
done
sleep 1
paplay /fixtures/voice.wav
for n in $(seq 1 50);do
  if grep -q 'Keyboard 29 0' /tmp/portal.log;then break;fi
  sleep .5
done
sleep 1
grep -q 'завтра' "$dir"/history/*.json
test "$(find "$dir/history" -name '*.json'|wc -l)" -eq 1
test "$(grep Keyboard /tmp/portal.log | cut -d' ' -f2- | tr '\n' ' ')" = "29 1 47 1 47 0 29 0 "
xclip -o -selection clipboard | grep clipboard-before
if xdotool search --onlyvisible --name '^Sona$';then exit 3;fi
echo 'Wayland keyboard-only access, repeat, transcript, Ctrl+V, clipboard and focus OK'
