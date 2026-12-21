# Soundforge

Soundboard and real-time voice changer for Windows and Linux. Built with Tauri 2, Rust and Svelte 5.

## Features

- **Soundboard:** import MP3, WAV, OGG, FLAC, M4A by button or drag and drop. Sounds overlap, each has its own volume and global hotkey. Categories, search and favorites.
- **Trimming:** play only second x to y of a clip. The file stays whole, so you can switch back to the full clip any time, or keep a cut and the full clip side by side ("Kopie anlegen").
- **Voice changer:** real-time effect chain with pitch shift, high/low-pass filters, robot (ring modulator), distortion, bitcrusher, echo and reverb. Eleven built-in voices, plus your own mixes saved as presets.
- **Push-to-talk effect:** the effect is audible only while a hotkey is held. A second hotkey toggles it permanently.
- **Recorder:** record your microphone or desktop audio (WASAPI loopback); the clip lands in the soundboard.
- **Monitoring:** hear your voice and/or the sounds on a second device, such as your headphones.
- Noise gate, mic gain, level meter, tray icon, autostart, dark glass UI with a plain view.

## Install

Downloads are on the [releases page](https://github.com/anelkoo/soundforge/releases).

| System | File |
|---|---|
| Windows | `Soundforge_x.y.z_x64-setup.exe` or `.msi` |
| Debian, Ubuntu, Mint, Pop!_OS | `Soundforge_x.y.z_amd64.deb`: `sudo apt install ./Soundforge_*.deb` |
| Fedora, openSUSE | `Soundforge-x.y.z-1.x86_64.rpm`: `sudo dnf install ./Soundforge-*.rpm` |
| Arch, Manjaro, EndeavourOS | `PKGBUILD` from the release: `makepkg -si` in its folder |
| Any other Linux | `Soundforge_x.y.z_amd64.AppImage`: `chmod +x` and run |

## Setup

### Windows

1. Install [VB-Audio Virtual Cable](https://vb-audio.com/Cable/) and restart Windows.
2. Start Soundforge. Under **Audio**, pick your microphone, `CABLE Input` as output, and your headphones under "Mithören".
3. In Discord, games etc. choose `CABLE Output` as the microphone.

The installers are not code-signed yet, so SmartScreen warns: "More info", then "Run anyway".

### Linux

Needs PulseAudio or PipeWire with `pipewire-pulse`, and `pactl` (Debian/Ubuntu: `pulseaudio-utils`, Arch: `libpulse`).

1. Start Soundforge. It creates the virtual devices `Soundforge-Output` and `Soundforge-Mic` and removes them on exit.
2. Under **Audio**, pick your microphone and `Soundforge-Output` as output.
3. In Discord etc. choose `Soundforge-Mic` as the microphone.

Desktop recording uses the "Monitor of …" sources. Global hotkeys work on X11; on Wayland they only work while the window is focused, because Wayland does not let apps grab keys globally.

## Development

```powershell
npm install
npm run tauri dev
```

Release build with installers (they end up in `src-tauri/target/release/bundle`):

```powershell
npm run tauri build
```

## Data

Settings and imported sounds live in `%APPDATA%\com.soundforge.app` (`config.json`, `sounds/`).

## Known limits

- No formant shifting: large pitch shifts sound like chipmunk or giant, not like another person.
- The pitch shifter is a simple granular one and adds about 40 ms of latency while it is on.
- VB-Cable cannot be bundled (license), so it has to be installed separately on Windows.

## Releasing

Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, then push a tag such as `v0.2.0`. The `Release` workflow builds Windows and Linux packages and attaches them, plus an AUR `PKGBUILD`, to the GitHub release.
