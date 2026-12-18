# Soundforge

Soundboard and real-time voice changer for Windows. Built with Tauri 2, Rust and Svelte 5.

## Features

- **Soundboard:** import MP3, WAV, OGG, FLAC, M4A by button or drag and drop. Sounds overlap, each has its own volume and global hotkey. Categories, search and favorites.
- **Trimming:** play only second x to y of a clip. The file stays whole, so you can switch back to the full clip any time, or keep a cut and the full clip side by side ("Kopie anlegen").
- **Voice changer:** real-time effect chain with pitch shift, high/low-pass filters, robot (ring modulator), distortion, bitcrusher, echo and reverb. Eleven built-in voices, plus your own mixes saved as presets.
- **Push-to-talk effect:** the effect is audible only while a hotkey is held. A second hotkey toggles it permanently.
- **Recorder:** record your microphone or desktop audio (WASAPI loopback); the clip lands in the soundboard.
- **Monitoring:** hear your voice and/or the sounds on a second device, such as your headphones.
- Noise gate, mic gain, level meter, tray icon, start with Windows, dark glass UI with a plain view.

## Setup

1. Install [VB-Audio Virtual Cable](https://vb-audio.com/Cable/) and restart Windows.
2. Start Soundforge. Under **Audio**, pick your microphone, `CABLE Input` as output, and your headphones under "Mithören".
3. In Discord, games etc. choose `CABLE Output` as the microphone.

## Development

```powershell
npm install
npm run tauri dev
```

Release build with installer (MSI and NSIS end up in `src-tauri/target/release/bundle`):

```powershell
npm run tauri build
```

## Data

Settings and imported sounds live in `%APPDATA%\com.soundforge.app` (`config.json`, `sounds/`).

## Known limits

- No formant shifting: large pitch shifts sound like chipmunk or giant, not like another person.
- The pitch shifter is a simple granular one and adds about 40 ms of latency while it is on.
- VB-Cable cannot be bundled (license), so it has to be installed separately.
