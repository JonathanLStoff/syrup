# Linux Build Dependencies

Linux builds depend only on the system packages required by the Cargo features you enable. Headless builds (`syrup-audio-processors-headless`, `syrup-dsp`, etc.) require no X11, Wayland, OpenGL, or WebKitGTK packages.

## Debian / Ubuntu Packages

### Audio & Plugin Hosting

- `libasound2-dev` — ALSA audio and MIDI I/O. The `formats` feature needs it too, because `atome` links it even when it only reads files. So do `devices` and `standalone`
- `cmake` — builds the Opus library (only with the `formats-opus` feature)
- `libjack-jackd2-dev` — JACK audio backend (only when `jack` feature is enabled)
- `ladspa-sdk` — LADSPA plugin hosting (only when `host-ladspa` feature is enabled; custom include path also supported)

### Core & Typography

- `libcurl4-openssl-dev` — HTTP requests through the curl library of the system, with its certificates and proxies (only with the `libcurl` feature). Without that feature, HTTP needs no system package
- `libfreetype-dev` (or `libfreetype6-dev`) — system font rasterization
- `libfontconfig1-dev` — system font discovery

### X11 GUI

- `libx11-dev`
- `libxcomposite-dev`
- `libxcursor-dev`
- `libxext-dev`
- `libxinerama-dev`
- `libxrandr-dev`
- `libxrender-dev`
- `libxi-dev`

### Native Wayland GUI

- `libwayland-dev`
- `libxkbcommon-dev`

### WebView, OpenGL & Video

- `libwebkit2gtk-4.1-dev` (or `libwebkit2gtk-4.0-dev` on older distributions) — `syrup-gui-extra` (`wry` / Tauri)
- `libegl-dev`
- `libglu1-mesa-dev`
- `mesa-common-dev` (or `libgles2-mesa-dev` / `libgles-dev` for embedded OpenGL ES builds)
- `libgstreamer1.0-dev` and `libgstreamer-plugins-base1.0-dev` (optional runtime/dev for OS-delegated H.264 in `syrup-video` / `vtome`)

## Quick Install (Debian / Ubuntu Full Development Environment)

```bash
sudo apt-get update && sudo apt-get install -y \
  libasound2-dev libjack-jackd2-dev ladspa-sdk \
  libcurl4-openssl-dev libfreetype-dev libfontconfig1-dev \
  libx11-dev libxcomposite-dev libxcursor-dev libxext-dev \
  libxinerama-dev libxrandr-dev libxrender-dev libxi-dev \
  libwayland-dev libxkbcommon-dev \
  libwebkit2gtk-4.1-dev libegl-dev libglu1-mesa-dev mesa-common-dev
```
