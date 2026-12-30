#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
test -x dist/sona-linux-x64
mkdir -p .cache/smoke
cp .cache/voice.wav tests/receiver.c tests/mock-portal.c tests/linux.sh tests/window.sh tests/gnome.sh tests/wayland.sh tests/cursor.sh .cache/smoke/
cp -R models .cache/smoke/
chmod -R a+rX .cache/smoke
for script in linux window gnome wayland cursor; do
docker run --rm --platform linux/amd64 --network=none --shm-size=512m \
    -v "$PWD/.cache/smoke:/fixtures:ro" -v "$PWD/dist:/out:ro" \
    sona-tests:bookworm timeout 100 dbus-run-session -- xvfb-run -a sh "/fixtures/$script.sh"
done
