#!/bin/sh
# Run in the Debian builder with the release executable mounted at /out/sona-linux-x64.
set -eu
pkg=$(mktemp -d)
mkdir -p "$pkg/DEBIAN" "$pkg/usr/bin" "$pkg/usr/share/applications" \
 "$pkg/usr/share/icons/hicolor/128x128/apps" "$pkg/usr/share/doc/sona"
install -m 755 /out/sona-linux-x64 "$pkg/usr/bin/sona"
install -m 644 128x128.png "$pkg/usr/share/icons/hicolor/128x128/apps/sona.png"
install -m 644 TinyASR.txt THIRD-PARTY-NOTICES.txt "$pkg/usr/share/doc/sona/"
cat > "$pkg/DEBIAN/control" <<'CONTROL'
Package: sona
Version: 0.3.5
Architecture: amd64
Maintainer: Sona
Priority: optional
Section: sound
Depends: libc6 (>= 2.36), libgcc-s1, libgtk-3-0 | libgtk-3-0t64, libwebkit2gtk-4.1-0, libasound2 | libasound2t64, libayatana-appindicator3-1, libssl3 | libssl3t64, libx11-6, libxdo3, wl-clipboard, ca-certificates, gstreamer1.0-plugins-good
Description: Sona offline voice typing
 Local TinyASR dictation, transcription and audio history.
CONTROL
cat > "$pkg/usr/share/applications/sona.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Sona
GenericName=Voice typing
GenericName[ru]=Голосовой ввод
Comment=Dictate and transcribe recordings on this device
Exec=sona
Icon=sona
Terminal=false
Categories=AudioVideo;Audio;Utility;
StartupWMClass=sona
DESKTOP
dpkg-deb --root-owner-group -Zxz -z4 --build "$pkg" /out/Sona-0.3.5-linux-amd64.deb
dpkg-deb -I /out/Sona-0.3.5-linux-amd64.deb
dpkg-deb -c /out/Sona-0.3.5-linux-amd64.deb | grep -E 'bin/sona|desktop|png'
