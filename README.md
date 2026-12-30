# Sona

Local desktop dictation in Russian, English and Ukrainian. The Rust backend uses Tauri 2, CPAL, Symphonia and [TinyASR](https://github.com/dkaraush/tinyasr). The two windows use HTML, CSS and JavaScript with no external assets.

## Using Sona

Choose a language before recording or importing. The first launch downloads about 36 MB from [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR). A pinned revision and SHA-256 checks protect the cache. Speech recognition then works offline. Microphone and file audio stay on the device.

1. Put the caret in the destination app. Press Option+Shift+Space on macOS, Alt+Shift+Space on Windows or X11. Tap again to finish, or hold the shortcut for at least 350 ms and release to finish. Capture starts immediately. Short live captions are provisional. A second pass uses the complete recording. If that pass returns nothing, Sona uses the finalized live transcript. A check mark confirms copying to the clipboard.
2. Dictation replaces the clipboard contents with the transcript. With automatic paste enabled, Sona also sends a paste command if the target is still active. The target check is per application on macOS and per window on Windows and X11. A newly focused field in the same target may still receive the paste. Sona cannot confirm that another app accepted the text.
3. Starting from the main button records to history and the clipboard. Drag one local audio file into the main window or use Import. Imported files go to history without pasting. WAV, MP3, AAC in M4A, Ogg Opus and FLAC have been exercised with a synthesized Russian sentence.
4. Use history to play audio, filter, search, copy, delete or retry with the selected language. A successful retry replaces the old transcript. Closing the window keeps the app running. Open it again from the tray or dock and use the tray menu to quit.

On macOS, grant Microphone access on the first recording. For automatic paste click the permission button in Sona, then allow Sona under System Settings → Privacy & Security → Accessibility. Without permission, use Command+V. On Windows, elevated apps may reject paste from a normal process. On Linux, X11 supports global keys and paste. For Wayland, start Sona and bind `sona --toggle` to a system shortcut for the running app. Use Ctrl+V or copy from history. Clipboard integration depends on compositor support.

## Packages

- Apple Silicon, macOS 12 or later. The local .app is ad-hoc signed, without notarization.
- Windows x64. The per-user installer includes WebView2Loader and the Microsoft WebView2 bootstrapper for systems missing the runtime. The installer is unsigned.
- Debian 12 x64 with WebKitGTK 4.1. Install with `sudo apt install ./Sona-0.1.1-linux-amd64.deb` in the downloads folder. Other distributions need equivalent runtime libraries.

## Local data

Settings show the history directory. Its parent holds settings, model cache and a startup status file. Each history item has a JSON transcript and a 16 kHz mono PCM WAV copy. Imported originals remain untouched. Data is kept locally in cleartext until deleted. Uninstalling the binary does not erase the data. A recording takes about 1.9 MB per minute.

## Development

Use current stable Rust, Node.js 24 and the platform's [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). Linux also needs ALSA and OpenSSL development headers. Run commands from the project root.

```sh
npm ci
npm run dev
cargo test --locked --release --features custom-protocol
cargo clippy --locked --release --features custom-protocol --no-deps -- -D warnings
npx playwright install webkit chromium
npm run test:ui
BROWSER=chromium npm run test:ui
```

For a native release run `npm run build -- --ci --bundles app` on macOS, using `nsis` on Windows or `deb` on Linux. A manual GitHub Actions workflow builds artifacts without publishing a release. The packaging directory also contains installer definitions used for local cross-builds.

On macOS, `sh scripts/test-asr.sh` uses the Milena system voice and FFmpeg to generate fixtures, then exercises the model cache, five formats and live recognition. For a Linux end-to-end test place the release ELF at `dist/sona-linux-x64`, generate those fixtures, build the test image with `docker build --platform linux/amd64 -t sona-tests:bookworm - < tests/linux.Dockerfile`, and run `sh scripts/test-linux.sh`. This test uses Xvfb, a synthetic PulseAudio monitor and a disposable GTK input in a network-isolated container.

The vendored TinyASR source is pinned by scripts/vendor.py. Loading credentials is unnecessary. The runtime downloads only the three model files listed in src/model.rs. See vendor/tinyasr/LICENSE and packaging/THIRD-PARTY-NOTICES.txt for upstream notices.
