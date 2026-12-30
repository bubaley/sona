# Only run in the test image, with an isolated Xvfb server and synthetic data.
set -eu
test -f /fixtures/window.sh && test -f /out/sona-linux-x64 || exit 2
export HOME=/home/tester LANG=C.UTF-8 XDG_RUNTIME_DIR=/home/tester/run
mkdir -p "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
export LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1
openbox > /tmp/openbox.log 2>&1 &
sleep 1
dir="$HOME/.local/share/local.sona.dictation"
mkdir -p "$dir"
cp -R /fixtures/models "$dir"/
cp /out/sona-linux-x64 "$HOME/sona"
chmod +x "$HOME/sona"
echo '{"show_tray":false,"onboarded":true}' > "$dir/settings.json"
./sona &
pid=$!
for n in $(seq 1 50); do
  kill -0 "$pid"
  if test -f "$dir/status.json" && grep -q '"main":true' "$dir/status.json" && grep -q '"model":true' "$dir/status.json"; then break; fi
  sleep 1
done
cat "$dir/status.json";echo
w=$(xdotool search --onlyvisible --name '^Sona$' | head -1)
test -n "$w"
position(){
  geometry=$(xdotool getwindowgeometry --shell "$w")
  X=$(echo "$geometry" | sed -n 's/^X=//p')
  Y=$(echo "$geometry" | sed -n 's/^Y=//p')
  WIDTH=$(echo "$geometry" | sed -n 's/^WIDTH=//p')
  HEIGHT=$(echo "$geometry" | sed -n 's/^HEIGHT=//p')
  echo "position $X $Y size $WIDTH $HEIGHT"
}
position
test "$WIDTH" -eq 900
xprop -id "$w" _NET_FRAME_EXTENTS | grep -F "= 0, 0, 0, 0"
sleep 1
initial=$X
xdotool mousemove --window "$w" 355 32 mousedown 1 sleep .4 mousemove_relative 75 60 sleep .3 mouseup 1
sleep .5
position
test "$initial" -ne "$X"
echo "drag ok"
xdotool mousemove --window "$w" 79 34 click 1
sleep 1
position
test "$WIDTH" -gt 900
echo "maximize ok"
xdotool mousemove --window "$w" 79 34 click 1
sleep 1
position
test "$WIDTH" -eq 900
echo "restore ok"
xdotool mousemove --window "$w" 54 34 click 1
sleep 1
xprop -id "$w" _NET_WM_STATE | grep HIDDEN
echo "minimize ok"
xdotool windowactivate "$w"
sleep 1
xdotool mousemove --window "$w" 29 34 click 1
sleep 1
kill -0 "$pid"
if xdotool search --onlyvisible --name '^Sona$'; then exit 8;fi
echo "hide on close ok"
./sona
sleep 1
xdotool search --onlyvisible --name '^Sona$'
echo "reopen ok"

# Navigate from the settings title to Edit, record the chord, then save.
sleep 1
xdotool windowactivate "$w"
xdotool mousemove --window "$w" 854 34 click 1
sleep .8
xdotool key --delay 100 Tab Tab Tab Tab Tab Return
sleep .5
xdotool key --delay 80 ctrl+shift+m
sleep .4
xdotool key Return
sleep 1
grep -q 'Ctrl+Shift+KeyM' "$dir/settings.json"
echo "remap via editor OK"
kill "$pid"
wait "$pid" || true
: > "$dir/status.json"
./sona --background &
pid=$!
for n in $(seq 1 30);do
  if grep -q '"main":true' "$dir/status.json" && grep -q '"model":true' "$dir/status.json"; then break;fi
  sleep .5
done
grep -q '"shortcut":true' "$dir/status.json"
echo "registered after restart"
