#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p .cache
clang -fobjc-arc -framework AppKit -framework AVFoundation -framework ApplicationServices tests/paste.m -o .cache/paste-test
.cache/paste-test
