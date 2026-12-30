FROM debian:bookworm-slim
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential pkg-config libgtk-3-dev libwebkit2gtk-4.1-0 libayatana-appindicator3-1 \
    libssl3 libasound2 libxdo3 libxtst6 ca-certificates xvfb xauth dbus-x11 pulseaudio \
    pulseaudio-utils libasound2-plugins openbox xdotool x11-utils xclip wl-clipboard sway fonts-dejavu-core && useradd --create-home tester
USER tester
ENV HOME=/home/tester LANG=C.UTF-8
WORKDIR /home/tester
