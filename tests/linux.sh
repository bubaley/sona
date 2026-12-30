set -eu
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
echo '{"lang":"ru","show_tray":false,"onboarded":true}' > "$dir/settings.json"
for mode in tap hold; do
if test "$mode" = hold; then
  export SONA_TEST_CUSTOM=1
  echo '{"lang":"ru","show_tray":false,"onboarded":true,"hotkey":"Ctrl+Shift+KeyD","interface":"en","copy_after":true,"hud_position":"left"}' > "$dir/settings.json"
fi
: > "$dir/status.json"
./sona --background &
pid=$!
for n in $(seq 1 50); do
  kill -0 "$pid"
  if test -f "$dir/status.json" && grep -q '"main":true' "$dir/status.json" && grep -q '"model":true' "$dir/status.json"; then break; fi
  sleep 1
done
cat "$dir/status.json"
echo
grep -q '"main":true' "$dir/status.json"
grep -q '"hud":true' "$dir/status.json"
grep -q '"shortcut":true' "$dir/status.json"
grep -q '"model":true' "$dir/status.json"
cc /fixtures/receiver.c -o receiver $(pkg-config --cflags --libs gtk+-3.0) -lX11 -l:libXtst.so.6
printf "clipboard-before-dictation" | xclip -in -selection clipboard
echo "Testing $mode"
SONA_ISOLATED_XVFB=1 ./receiver "$mode" &
receiver=$!
sleep 2
paplay /fixtures/voice.wav
wait "$receiver" || { ls -al "$dir/history"; cat "$dir"/history/*.json; exit 1; }
cat "$dir"/history/*.json
echo
sleep 1
if test "$mode" = hold; then
  xclip -o -selection clipboard | grep 'завтра'
else
  xclip -o -selection clipboard | grep 'clipboard-before-dictation'
fi
test -z "$(pactl list short source-outputs)"
kill -0 "$pid"
kill "$pid"
wait "$pid" || true
done
test "$(find "$dir/history" -name '*.json' | wc -l)" -eq 2
echo "X11 tap and hold, microphone, persistence, clipboard and paste OK"
