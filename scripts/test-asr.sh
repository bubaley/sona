#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p .cache
say -v Milena --output-file=.cache/voice.aiff 'Привет, проверка записи. Давай встретимся завтра в пять часов вечера.'
ffmpeg -y -loglevel error -i .cache/voice.aiff -ar 44100 -ac 2 .cache/voice.wav
for ext in mp3 m4a flac; do
  ffmpeg -y -loglevel error -i .cache/voice.aiff ".cache/voice.$ext"
done
ffmpeg -y -loglevel error -i .cache/voice.aiff -c:a libopus .cache/voice.ogg
cargo test --locked --release --features custom-protocol -- --include-ignored --nocapture
