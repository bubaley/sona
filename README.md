# Sona

Local desktop dictation in Russian, English and Ukrainian. The Rust backend uses Tauri 2, CPAL, Symphonia and [TinyASR](https://github.com/dkaraush/tinyasr). The two windows use HTML, CSS and JavaScript with no external assets.

## Using Sona

Choose a language before recording or importing. The first launch downloads about 36 MB from [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR). A pinned revision and SHA-256 checks protect the cache. Speech recognition then works offline. Microphone and file audio stay on the device.

1. Put the caret in the destination app. Press Option+Shift+Space on macOS, Alt+Shift+Space on Windows or Ctrl+Alt+Space on Linux. Click the shortcut during setup or in Settings → Dictation. Press a combination or select modifiers and a main key with the mouse, then click Save. A conflict leaves the previous shortcut in place. Tap again to finish, or hold the shortcut for at least 350 ms and release to finish. Short live captions are provisional. A second pass uses the complete recording. If that pass returns nothing, Sona uses the finalized live transcript.
2. Shortcut dictation always attempts insertion at the current caret. Keep the intended editor focused until insertion finishes. On macOS, grant Microphone and Accessibility during setup or use the permission notice above the recorder. Sona sends Command+V without inspecting the destination field. Elevated Windows apps may reject input. Sending input cannot guarantee that an editor accepted it.
3. **Keep text on the clipboard** is off by default. Windows uses Unicode input. macOS and X11 temporarily place text on the clipboard for pasting, then restore supported previous contents unless the clipboard changed. Third-party clipboard managers may see the temporary text. Turn the switch on to keep the transcript after every dictation. The main record button saves to history and follows this switch without inserting elsewhere.
4. Drag one local audio file into the main window or use Import. Imported files go to history without pasting or copying. WAV, MP3, AAC in M4A, Ogg Opus and FLAC have been exercised with a synthesized Russian sentence. History supports playback, search, filters, manual copy, deletion and retry with the selected language. A successful retry replaces the old transcript.
5. Closing the main window keeps shortcuts available and hides the Dock icon on macOS. Settings → Application has separate controls for launch at login (off by default) and the tray icon (on by default). Login launches Sona in the background without activating the microphone. Open Sona again to restore the window. Quit from Settings or the tray.

Choose Russian or English for the interface in setup or Settings → App. The speech language is selected separately in the main window.

On Wayland, approve the shortcut in the desktop portal. The desktop controls the actual binding. If GlobalShortcuts is unavailable, bind `sona --toggle` to a system shortcut for the running app (tap mode). Use Ctrl+V with copying enabled or copy from history. Clipboard integration depends on compositor support.

## Packages and updates

Choose the installer for your system in [Releases](https://github.com/bubaley/sona/releases/latest).

- Apple Silicon, macOS 12 or later. Open the DMG and drag Sona to Applications. The app is ad-hoc signed, without Apple notarization. macOS may require approval in Privacy & Security and a fresh grant of Accessibility after updates.
- Windows x64. Run the NSIS installer ending in `-setup.exe`. The app uses WebView2. The installer does not have a Windows publisher certificate.
- Linux x64. Make the AppImage executable or run `sudo apt install ./Sona-0.3.2-linux-amd64.deb` in the downloads folder on Ubuntu 24.04. A desktop session and audio input are required.

Sona checks GitHub Releases at startup and every six hours. Use Settings → Application to check manually or install an available version while idle. The app verifies the update signature with its embedded public key before installation and restart. You do not need to download the signatures, manifest or macOS update archive manually.

## Local data

Settings show the history directory. Its parent holds settings, model cache and a startup status file. Each history item has a JSON transcript and a 16 kHz mono PCM WAV copy. Imported originals remain untouched. Data is kept locally in cleartext until deleted. Uninstalling the binary does not erase the data. A recording takes about 1.9 MB per minute.

## Development

Use current stable Rust, Node.js 24 and the platform's [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). Linux also needs ALSA and OpenSSL development headers. Run commands from the project root.

```sh
npm ci
npm run dev
npm run lint
cargo test --locked --release --features custom-protocol
cargo clippy --locked --release --features custom-protocol --all-targets --no-deps -- -D warnings
npx playwright install webkit chromium
npm run test:ui
BROWSER=chromium npm run test:ui
```

For a local build without an update signing key use `npm run build -- --ci --bundles app --config '{"bundle":{"createUpdaterArtifacts":false}}'` on macOS, using `nsis` on Windows or `deb` on Linux. The packaging directory also contains installer definitions used for local cross-builds.

GitHub Actions checks the workflows with actionlint, runs ESLint and UI tests in Chromium and WebKit, and gates publication on rustfmt, Clippy, tests and native builds on all three platforms. macOS also tests the pasteboard and recognition using a system-generated Russian phrase. The model cache is verified before use. Pull requests do not receive release credentials. Main builds use the repository secret `TAURI_SIGNING_PRIVATE_KEY` and package signed update assets. Each new version publishes once after all platforms pass, with a matching `latest.json`. Bump Cargo.toml, tauri.conf.json, package.json, both lockfiles and local installer definitions together. A fork needs its own key pair, public key and release endpoint. Keep the private key outside the checkout.

On macOS, `sh scripts/test-paste.sh` exercises a private pasteboard with synthetic data without sending keystrokes. `sh scripts/test-asr.sh` uses the Milena system voice and FFmpeg to generate fixtures, then exercises the model cache, five formats and live recognition. For a Linux end-to-end test place the release ELF at `dist/sona-linux-x64`, generate those fixtures, build the test image with `docker build --platform linux/amd64 -t sona-tests:bookworm - < tests/linux.Dockerfile`, and run `sh scripts/test-linux.sh`. This test uses Xvfb, a synthetic PulseAudio monitor and a disposable GTK input in a network-isolated container. A second Xvfb session uses Openbox to exercise dragging, maximizing, minimizing, closing and reopening the Linux window.

The vendored TinyASR source is pinned by scripts/vendor.py. Loading credentials is unnecessary. The runtime downloads only the three model files listed in src/model.rs. See vendor/tinyasr/LICENSE and packaging/THIRD-PARTY-NOTICES.txt for upstream notices.
