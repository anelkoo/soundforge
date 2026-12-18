# Soundforge – Plan

Soundboard and real-time voice changer for Windows.

## Audio routing

Windows apps need the processed audio as a microphone, which requires a virtual audio device. Phase 1 relies on VB-Audio Virtual Cable (free, installed by the user; its license does not allow bundling it).

`Real mic -> Soundforge (effects + soundboard mix) -> CABLE Input -> Discord etc. uses "CABLE Output" as mic`

A second output goes to the user's headphones for monitoring.

## Stack

- Tauri 2 (desktop shell, Windows first)
- Rust audio engine: `cpal` (WASAPI I/O), `symphonia` (decoding), `rubato` (resampling), custom DSP
- Svelte 5 + TypeScript UI
- Tauri global-shortcut plugin for hotkeys
- Settings as JSON in `%APPDATA%`

## Phases

1. **Skeleton**: device listing, mic passthrough (input -> output), CI build
2. **Soundboard**: import via drag and drop, grid, play to virtual cable and headphones at once, per-sound volume, stop all, hotkeys
3. **Voice changer**: real-time effect chain (target latency under 30 ms), presets (robot, deep, chipmunk, echo, radio, monster), toggle hotkey, mic gain, noise gate
4. **Polish**: tray icon, autostart, setup check for VB-Cable, installer (MSI/NSIS)
5. **Later**: custom preset editor, shareable sound packs, own virtual driver, AI voices (RVC)

## Risks

- Latency: WASAPI shared mode is probably enough; fall back to exclusive mode if not.
- Natural-sounding pitch shift is the hardest DSP part; start with a simple granular shifter.
- Users must install VB-Cable themselves.

## Status (2026-12-18)

Phases 1-4 done, plus extras from the interview: recorder (mic + desktop loopback), push-to-talk effect, preset editor, soundboard categories/search/favorites. Open: formant shifting, own virtual driver, AI voices.
