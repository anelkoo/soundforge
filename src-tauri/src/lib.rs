mod audio;
mod dsp;
mod files;
#[cfg(target_os = "linux")]
mod vmic;

use audio::{Cmd, Engine, Mix, Setup};
use dsp::FxParams;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};

type Res<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Default)]
struct AppState {
    engine: Mutex<Option<Engine>>,
    /// Decoded sounds at the engine rate, keyed by file name.
    cache: Mutex<HashMap<String, Arc<Vec<f32>>>>,
    recorder: Mutex<Option<(files::Recorder, String)>>,
}

fn data_dir(app: &AppHandle) -> Res<PathBuf> {
    let dir = app.path().app_data_dir().map_err(err)?;
    std::fs::create_dir_all(dir.join("sounds")).map_err(err)?;
    Ok(dir)
}

fn sound_path(app: &AppHandle, file: &str) -> Res<PathBuf> {
    // Only plain file names: never leave the sounds folder.
    if file.contains(['/', '\\']) || file.contains("..") {
        return Err("ungültiger Dateiname".into());
    }
    Ok(data_dir(app)?.join("sounds").join(file))
}

/// A unique file name in the sounds folder, built from a readable stem.
fn new_file_name(stem: &str, ext: &str) -> String {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let clean: String = stem
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(40)
        .collect();
    format!("{clean}-{ms}.{ext}")
}

#[derive(Serialize)]
struct NewSound {
    file: String,
    name: String,
}

#[tauri::command]
fn list_devices() -> Res<audio::Devices> {
    audio::list_devices().map_err(err)
}

#[tauri::command]
async fn start_engine(
    state: State<'_, AppState>,
    input: String,
    output: String,
    monitor: Option<String>,
    mix: Mix,
    fx: FxParams,
    fx_on: bool,
) -> Res<u32> {
    let mut slot = state.engine.lock().unwrap();
    let old_rate = slot.as_ref().map(|e| e.rate);
    *slot = None; // free the devices first
    let engine = audio::start(Setup { input, output, monitor, mix, fx, fx_on }).map_err(|e| format!("{e:#}"))?;
    if old_rate != Some(engine.rate) {
        state.cache.lock().unwrap().clear();
    }
    let rate = engine.rate;
    *slot = Some(engine);
    Ok(rate)
}

#[tauri::command]
fn stop_engine(state: State<AppState>) {
    *state.engine.lock().unwrap() = None;
}

fn send(state: &AppState, c: Cmd) {
    if let Some(e) = state.engine.lock().unwrap().as_ref() {
        e.send(c);
    }
}

#[tauri::command]
fn set_mix(state: State<AppState>, mix: Mix) {
    send(&state, Cmd::Mix(mix));
}

#[tauri::command]
fn set_fx(state: State<AppState>, fx: FxParams) {
    send(&state, Cmd::Fx(fx));
}

#[tauri::command]
fn set_fx_on(state: State<AppState>, on: bool) {
    send(&state, Cmd::FxOn(on));
}

#[tauri::command]
fn get_level(state: State<AppState>) -> f32 {
    state.engine.lock().unwrap().as_ref().map(|e| e.level()).unwrap_or(0.0)
}

#[tauri::command]
async fn play_sound(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    file: String,
    volume: f32,
    start: Option<f32>,
    end: Option<f32>,
) -> Res<()> {
    let rate = state
        .engine
        .lock()
        .unwrap()
        .as_ref()
        .map(|e| e.rate)
        .ok_or("Audio ist nicht gestartet. Wähle in Audio ein Mikrofon und einen Ausgang.")?;
    let cached = state.cache.lock().unwrap().get(&file).cloned();
    let data = match cached {
        Some(d) => d,
        None => {
            let (samples, from) = files::decode(&sound_path(&app, &file)?).map_err(|e| format!("{e:#}"))?;
            let d = Arc::new(dsp::resample(&samples, from, rate));
            state.cache.lock().unwrap().insert(file, d.clone());
            d
        }
    };
    // Trim points are seconds; 0 or missing means the whole clip.
    let idx = |t: Option<f32>| t.filter(|t| *t > 0.0).map(|t| (t * rate as f32) as usize);
    let start = idx(start).unwrap_or(0);
    let end = idx(end).unwrap_or(usize::MAX);
    send(&state, Cmd::Play { id, data, vol: volume, start, end });
    Ok(())
}

#[derive(Serialize)]
struct Wave {
    duration: f32,
    peaks: Vec<f32>,
}

/// Duration and a coarse waveform for the trim editor.
#[tauri::command]
async fn sound_wave(app: AppHandle, file: String, bins: usize) -> Res<Wave> {
    let (samples, rate) = files::decode(&sound_path(&app, &file)?).map_err(|e| format!("{e:#}"))?;
    let size = samples.len().div_ceil(bins.max(1)).max(1);
    let peaks = samples.chunks(size).map(|c| c.iter().fold(0f32, |m, x| m.max(x.abs()))).collect();
    Ok(Wave { duration: samples.len() as f32 / rate as f32, peaks })
}

#[tauri::command]
fn stop_sound(state: State<AppState>, id: String) {
    send(&state, Cmd::Stop(id));
}

#[tauri::command]
fn stop_all(state: State<AppState>) {
    send(&state, Cmd::StopAll);
}

#[tauri::command]
fn import_sound(app: AppHandle, path: String) -> Res<NewSound> {
    let src = Path::new(&path);
    files::decode(src).map_err(|e| format!("{}: {e:#}", src.display()))?; // reject files we cannot play
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("sound");
    let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("wav").to_lowercase();
    let file = new_file_name(stem, &ext);
    std::fs::copy(src, sound_path(&app, &file)?).map_err(err)?;
    Ok(NewSound { file, name: stem.to_string() })
}

#[tauri::command]
fn delete_sound(app: AppHandle, state: State<AppState>, file: String) -> Res<()> {
    state.cache.lock().unwrap().remove(&file);
    let p = sound_path(&app, &file)?;
    if p.exists() {
        std::fs::remove_file(p).map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
fn start_recording(app: AppHandle, state: State<AppState>, device: String, loopback: bool) -> Res<()> {
    let mut slot = state.recorder.lock().unwrap();
    if slot.is_some() {
        return Err("Es läuft schon eine Aufnahme.".into());
    }
    let file = new_file_name(if loopback { "Desktop" } else { "Mikrofon" }, "wav");
    let rec = files::record(device, loopback, sound_path(&app, &file)?).map_err(|e| format!("{e:#}"))?;
    *slot = Some((rec, file));
    Ok(())
}

#[tauri::command]
async fn stop_recording(state: State<'_, AppState>) -> Res<NewSound> {
    let (rec, file) = state.recorder.lock().unwrap().take().ok_or("Keine Aufnahme aktiv.")?;
    rec.finish().map_err(|e| format!("{e:#}"))?;
    let name = file.split('-').next().unwrap_or("Aufnahme").to_string();
    Ok(NewSound { file, name })
}

#[tauri::command]
fn load_config(app: AppHandle) -> Res<Option<String>> {
    Ok(std::fs::read_to_string(data_dir(&app)?.join("config.json")).ok())
}

#[tauri::command]
fn save_config(app: AppHandle, json: String) -> Res<()> {
    let dir = data_dir(&app)?;
    // Write then rename, so a crash never leaves a half-written config.
    let tmp = dir.join("config.json.tmp");
    std::fs::write(&tmp, json).map_err(err)?;
    std::fs::rename(tmp, dir.join("config.json")).map_err(err)
}

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .manage(AppState::default())
        .setup(|app| {
            #[cfg(target_os = "linux")]
            vmic::setup();
            let open = MenuItem::with_id(app, "open", "Öffnen", true, None::<&str>)?;
            let stop = MenuItem::with_id(app, "stop", "Alle Sounds stoppen", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Beenden", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &stop, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Soundforge")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => show(app),
                    "stop" => send(&app.state::<AppState>(), Cmd::StopAll),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show(tray.app_handle());
                    }
                })
                .build(app)?;
            // Started by autostart: stay in the tray.
            if std::env::args().any(|a| a == "--hidden") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps the voice changer running in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
                let _ = window.emit("hidden-to-tray", ());
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_devices,
            start_engine,
            stop_engine,
            set_mix,
            set_fx,
            set_fx_on,
            get_level,
            play_sound,
            sound_wave,
            stop_sound,
            stop_all,
            import_sound,
            delete_sound,
            start_recording,
            stop_recording,
            load_config,
            save_config
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, event| {
            if let RunEvent::Exit = event {
                #[cfg(target_os = "linux")]
                vmic::teardown();
            }
        });
}
