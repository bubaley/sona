#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p models
file=models/en-ru-uk.tzf.gz
sha=5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53
if [ ! -f "$file" ]; then
  curl -fsSL --retry 3 https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/en-ru-uk.tzf.gz -o "$file.part"
  echo "$sha  $file.part" | shasum -a 256 -c -
  mv "$file.part" "$file"
else
  echo "$sha  $file" | shasum -a 256 -c -
fi
