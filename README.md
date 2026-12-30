![Sona](docs/images/sona-cover.png)

<p align="center">
  <strong>Offline dictation for the apps you already use.</strong><br>
  Dictate a message or drop in an audio file.<br>
  English, Russian and Ukrainian. Your audio stays on your device.
</p>

<table>
  <tr>
    <td align="center" valign="top" width="33%">
      <a href="https://github.com/bubaley/sona/releases/download/v0.3.6/Sona-0.3.6-mac-arm64.dmg">
        <img src="docs/images/macos.webp" alt="Download Sona for macOS"><br>
        <strong>macOS</strong>
      </a><br>
      <sub>arm64 · DMG</sub>
    </td>
    <td align="center" valign="top" width="33%">
      <a href="https://github.com/bubaley/sona/releases/download/v0.3.6/Sona-0.3.6-windows-x64-setup.exe">
        <img src="docs/images/windows.webp" alt="Download Sona for Windows"><br>
        <strong>Windows</strong>
      </a><br>
      <sub>x64 · EXE</sub>
    </td>
    <td align="center" valign="top" width="33%">
      <a href="https://github.com/bubaley/sona/releases/download/v0.3.6/Sona-0.3.6-linux-x86_64.AppImage">
        <img src="docs/images/linux.webp" alt="Download Sona for Linux"><br>
        <strong>Linux</strong>
      </a><br>
      <sub>x64 · AppImage</sub>
    </td>
  </tr>
</table>

<p align="center">
  <a href="https://github.com/bubaley/sona/releases/download/v0.3.6/Sona-0.3.6-linux-amd64.deb">Ubuntu DEB</a>
   ·  <a href="https://github.com/bubaley/sona/releases/latest">Releases</a>
   ·  <a href="#installation-and-updates">Setup</a>
   ·  <a href="#development">Build</a>
</p>

## Dictate at the cursor

![Hold the shortcut, speak while Sona shows live captions, then release to paste the text into a message.](docs/images/voice.webp)

Place the cursor where you want the text. **Hold the shortcut** while you speak and release to paste. For a longer thought, **tap once to start and again to finish**. Keep the editor focused until Sona finishes transcribing.

| macOS | Windows | Linux |
| :---: | :---: | :---: |
| <kbd>Option</kbd> <kbd>Shift</kbd> <kbd>Space</kbd> | <kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>Space</kbd> | <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>Space</kbd> |

Change the shortcut during setup or in **Settings → Dictation**. Press a combination or pick the keys with your mouse, then click **Save**. If the shortcut is taken, Sona keeps the previous one.

## Record, import and find a transcript

<p>
  <a href="docs/images/home.webp"><img src="docs/images/home.webp" width="49%" alt="Sona recorder with the microphone, shortcut, waveform and audio drop zone"></a>
  <a href="docs/images/history.webp"><img src="docs/images/history.webp" width="49%" alt="Searchable history with a dictated message and an imported audio file, playback and copy controls"></a>
</p>

- **Record** in Sona to save a voice note without pasting it into another app.
- **Drop a file** onto the window or choose **Import**. Supported formats include WAV, MP3, AAC in M4A, Ogg Opus and FLAC. Imports leave the clipboard unchanged.
- **Search history** by word or filename, filter by source, play back a recording or copy its text if the paste failed. Select a different speech language and retry to replace the transcript on success.

On first launch Sona downloads about 36 MB from [Telegram's TinyASR model repository](https://huggingface.co/TelegramMessenger/TinyASR). After that, speech recognition works offline. Your microphone audio and files stay on your device.

## Installation and updates

Choose the [latest installer](https://github.com/bubaley/sona/releases/latest) for your system. Allow microphone access when prompted. Sona starts with your system language where supported and falls back to English. Click **TinyASR** at the bottom of the window to open **Settings → App**. Choose the speech language (English, Russian or Ukrainian) and interface language (system default, English or Russian) independently.

- Apple Silicon, macOS 12 or later. Open the DMG and drag Sona to Applications. For automatic pasting, enable Sona in **Privacy & Security → Accessibility**. The app is ad-hoc signed, without Apple notarization. macOS may require approval in Privacy & Security and a fresh grant of Accessibility after updates. Use the **Check permissions** button in **Settings → Dictation** to refresh both permissions. If Sona is already enabled but still asks for permission, remove its entry with the minus button. In **Sona → Settings → Dictation**, click **Allow pasting**, then enable Sona again in Accessibility.
- Windows x64. Run the NSIS installer ending in `-setup.exe`. The app uses WebView2. The installer does not have a Windows publisher certificate.
- Linux x64. Make the AppImage executable or run `sudo apt install ./Sona-0.3.6-linux-amd64.deb` in the downloads folder on Ubuntu 24.04. A desktop session and audio input are required.

Sona checks GitHub Releases on startup, every 15 minutes and when you return to the window after a minute or more. An update banner on the main screen opens the installation controls. Use **Settings → App** to check manually or install an available version while idle. The app verifies the update signature with its embedded public key before installation and restart. You do not need to download the signatures, manifest or macOS update archive manually.

<details>
<summary><strong>Shortcuts, clipboard and background recording</strong></summary>

A hold lasts at least 350 ms. Live captions are provisional. Sona transcribes the full recording when you finish and falls back to the finalized live transcript if the second pass returns nothing.

In **Settings → Indicator**, choose the bottom (default), top, left or right edge of the display. **At cursor** keeps the indicator near the pointer’s position at the start of recording. On macOS, you can click the controls without bringing Sona to the front. On Linux, precise placement requires a window manager that allows application positioning, such as XWayland.

The timer buttons are always visible by default. Choose **On hover** or **Hidden** to keep just the waveform and timer. Each button finishes the recording and saves it in history.

- **×** saves the recording without pasting or copying.
- **Copy** puts the transcript on the system clipboard without typing it.
- **↗** pastes into the focused field without pressing Enter.

Shortcut dictation sends input to the current cursor position. Sona cannot confirm whether the editor accepted it. Elevated Windows apps may reject input. On macOS, Sona sends Command+V without inspecting the target field.

**Keep text on the clipboard** is off by default. Windows uses Unicode input. macOS and X11 temporarily place text on the clipboard, then restore supported previous contents unless the clipboard changed. Third-party clipboard managers may see this temporary text. Turn the switch on to keep the transcript after each dictation, including recordings started from the main window.

On **Wayland**, open **Settings → Dictation**.

- **Shortcut** opens the system shortcut dialog. If GNOME lacks the GlobalShortcuts portal, choose a shortcut in Sona and click **Save** to add a GNOME custom shortcut. This fallback only receives a press, so tap once to start and again to finish. If you already created a manual shortcut for `sona --toggle`, remove that duplicate before assigning the same keys.
- **Enable pasting** saves your preference. Sona requests keyboard access from the desktop portal only when pasting, then closes the session after Ctrl+V. If your desktop supports restoring permission, Sona reuses the portal token after a restart or update. Turning off automatic pasting removes the saved token. You can still use the arrow to request a single paste.
- **System clipboard** uses `wl-clipboard` when available. The DEB lists it as a dependency. For AppImage on Ubuntu, run `sudo apt install wl-clipboard` and restart Sona. Otherwise Sona tries the available data-control or X11 clipboard. For temporary pastes with `wl-clipboard`, Sona restores plain text or an empty clipboard. It skips pasting over unsupported formats to protect the original data. Use **Copy** or enable **Keep text on the clipboard** if you prefer to replace the contents and paste with Ctrl+V yourself.
- On other desktops without a shortcut portal, assign `sona --toggle` to a custom keyboard shortcut. For an AppImage use the full path to the AppImage followed by `--toggle`.

Closing the main window leaves the shortcut active and hides the Dock icon on macOS. In **Settings → App**, you can enable launch at login (off by default) and hide the tray icon. Login starts Sona in the background with the microphone off. Open Sona again to restore the window. Quit from Settings or the tray.

</details>

<details>
<summary><strong>Local data and privacy</strong></summary>

Settings show the history directory. Its parent holds settings, model cache and a startup status file. Each history item has a JSON transcript and a 16 kHz mono PCM WAV copy. Imported originals remain untouched. Data is kept locally in cleartext until deleted. Uninstalling the binary does not erase the data. A recording takes about 1.9 MB per minute.

</details>

## Development

The Rust backend uses Tauri 2, CPAL, Symphonia and [TinyASR](https://github.com/dkaraush/tinyasr). The two windows use HTML, CSS and JavaScript with no external assets. The model cache uses a pinned revision and SHA-256 checks.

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

GitHub Actions checks the workflows with actionlint, runs ESLint and UI tests in Chromium and WebKit, and gates publication on rustfmt, Clippy, tests and native builds on all three platforms. macOS also tests the pasteboard and recognition using a system-generated Russian phrase. The model cache is verified before use. Pull requests do not receive release credentials. Main builds use the repository secret `TAURI_SIGNING_PRIVATE_KEY` and package signed update assets. Each new version publishes once after all platforms pass, with a matching `latest.json`. Bump Cargo.toml, tauri.conf.json, package.json, both lockfiles and local installer definitions together. Refresh the four installer links in this README when releasing a new version. A fork needs its own key pair, public key and release endpoint. Keep the private key outside the checkout.

On macOS, `sh scripts/test-paste.sh` exercises a private pasteboard with synthetic data without sending keystrokes. `sh scripts/test-asr.sh` uses the Milena system voice and FFmpeg to generate fixtures, then exercises the model cache, five formats and live recognition. For a Linux end-to-end test place the release ELF at `dist/sona-linux-x64`, generate those fixtures, build the test image with `docker build --platform linux/amd64 -t sona-tests:bookworm - < tests/linux.Dockerfile`, and run `sh scripts/test-linux.sh`. This test uses Xvfb, a synthetic PulseAudio monitor and a disposable GTK input in a network-isolated container. Additional sessions test the Linux window, the GNOME fallback with disposable settings, and a headless Sway compositor with a separate clipboard reader and simulated shortcut and keyboard portals. Portal dialogs and focus behavior still need testing on a physical GNOME desktop.

The vendored TinyASR source is pinned by scripts/vendor.py. Loading credentials is unnecessary. The runtime downloads only the three model files listed in src/model.rs. See vendor/tinyasr/LICENSE and packaging/THIRD-PARTY-NOTICES.txt for upstream notices.
