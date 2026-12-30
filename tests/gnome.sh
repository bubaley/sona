# Disposable D-Bus, virtual X display, audio and settings only.
set -eu
test -f /fixtures/wayland.sh && test -f /out/sona-linux-x64 || exit 2
export HOME=/home/tester LANG=C.UTF-8 XDG_RUNTIME_DIR=/home/tester/run
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=GNOME GSETTINGS_BACKEND=keyfile
export GSETTINGS_SCHEMA_DIR="$HOME/schemas"
mkdir -p "$XDG_RUNTIME_DIR" "$GSETTINGS_SCHEMA_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
export LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1
cat > "$GSETTINGS_SCHEMA_DIR/fake.gschema.xml" <<'XML'
<schemalist>
  <schema id="org.gnome.settings-daemon.plugins.media-keys" path="/org/gnome/settings-daemon/plugins/media-keys/">
    <key name="custom-keybindings" type="as"><default>['/test/other/']</default></key>
  </schema>
  <schema id="org.gnome.settings-daemon.plugins.media-keys.custom-keybinding">
    <key name="binding" type="s"><default>''</default></key>
    <key name="name" type="s"><default>''</default></key>
    <key name="command" type="s"><default>''</default></key>
  </schema>
</schemalist>
XML
glib-compile-schemas --strict "$GSETTINGS_SCHEMA_DIR"
openbox >/tmp/openbox.log 2>&1 &
pulseaudio --start --exit-idle-time=-1
pactl load-module module-null-sink sink_name=voice rate=44100
pactl set-default-sink voice
pactl set-default-source voice.monitor
echo 'pcm.!default { type pulse }' > "$HOME/.asoundrc"
dir="$HOME/.local/share/local.sona.dictation"
mkdir -p "$dir"
cp -R /fixtures/models "$dir"/
cp /out/sona-linux-x64 "$HOME/sona"
chmod +x "$HOME/sona"
echo '{"lang":"ru","show_tray":false,"onboarded":true}' > "$dir/settings.json"
./sona &
pid=$!
for n in $(seq 1 50);do
  if grep -q '"main":true' "$dir/status.json" 2>/dev/null && grep -q '"model":true' "$dir/status.json";then break;fi
  kill -0 "$pid"
  sleep .5
done
cat "$dir/status.json"
w=$(xdotool search --onlyvisible --name '^Sona$'|head -1)
xwininfo -id "$w" -shape | grep "Window shape extents"
sleep 1
xdotool windowactivate "$w"
xdotool mousemove --window "$w" 854 34 click 1
sleep .8
xdotool key --delay 100 Tab Tab Tab Tab Tab Return
sleep .6
xdotool key --delay 80 ctrl+shift+m
sleep .5
xdotool key Return
sleep 1
cat "$dir/settings.json"; echo
grep -q 'Ctrl+Shift+KeyM' "$dir/settings.json"

grep -q '/test/other/' "$HOME/.config/glib-2.0/settings/keyfile"
grep -q 'sona.*--toggle' "$HOME/.config/glib-2.0/settings/keyfile"
grep -q '"shortcut":true' "$dir/status.json"
kill "$pid";wait "$pid" || true
: >"$dir/status.json"
./sona --background &
pid=$!
sleep 3
cat "$dir/status.json"
grep -q '"shortcut":true' "$dir/status.json"
./sona --toggle
for n in 1 2 3 4 5; do ./sona --toggle & sleep .12; done
sleep 1
paplay /fixtures/voice.wav
sleep 1
if xdotool search --onlyvisible --name '^Sona$';then exit 3;fi
hud=$(xdotool search --onlyvisible --name 'Диктовка' |head -1)
xdotool getwindowgeometry "$hud"
xdotool mousemove --window "$hud" 197 110 sleep .6 mousemove --window "$hud" 85 108 sleep .2 click 1
sleep 4
grep -q 'завтра' "$dir"/history/*.json
test "$(find "$dir/history" -name '*.json'|wc -l)" -eq 1
echo 'GNOME shortcut saved, existing keys preserved, restart, repeated command, hidden main and HUD click OK'
