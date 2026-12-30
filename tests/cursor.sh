#!/bin/sh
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
openbox > /tmp/box.log 2>&1 &
sleep .4
# Check legacy settings at 1x and the new cursor mode at 2x.
for scale in 1 2; do
  export GDK_SCALE=$scale
  pos=cursor
  if test "$scale" = 1; then pos=follow; fi
  printf '{"lang":"ru","show_tray":false,"onboarded":true,"hud_position":"%s","hud_actions":"hover"}' "$pos" > "$dir/settings.json"
  : > "$dir/status.json"
  ./sona --background &
  pid=$!
  for n in $(seq 1 36);do
     if grep -q '"hud":true' "$dir/status.json" && grep -q '"model":true' "$dir/status.json";then break;fi
     sleep .5
  done
  printf 'before' | xclip -in -selection clipboard
  xdotool mousemove 500 450
  ./sona --toggle
  sleep 1
  hud=$(xdotool search --onlyvisible --name 'Диктовка' |head -1)
  expected="$((500-180*scale)),450"
  xdotool getwindowgeometry "$hud" | grep -F "Position: $expected "
  xdotool mousemove 860 580
  sleep .8
  xdotool getwindowgeometry "$hud" | grep -F "Position: $expected "
  paplay /fixtures/voice.wav
  xdotool mousemove --window "$hud" $((196*scale)) $((25*scale)) sleep .55 \
    mousemove --window "$hud" $((245*scale)) $((25*scale)) sleep .2 click 1
  for n in $(seq 1 30);do
    if xclip -o -selection clipboard |grep завтра;then break;fi
    sleep .5
  done
  test -z "$(pactl list short source-outputs)"
  xclip -o -selection clipboard |grep завтра
  kill "$pid";wait "$pid" || true
  echo "Position + hover + Copy OK for $pos"
done
