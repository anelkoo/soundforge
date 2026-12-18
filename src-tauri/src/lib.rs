mod audio;

use std::sync::Mutex;

#[derive(Default)]
struct AppState {
    passthrough: Mutex<Option<audio::Passthrough>>,
}

#[tauri::command]
fn list_devices() -> Result<audio::Devices, String> {
    audio::list_devices().map_err(|e| e.to_string())
}

#[tauri::command]
fn start_passthrough(
    state: tauri::State<AppState>,
    input: String,
    output: String,
) -> Result<(), String> {
    let mut slot = state.passthrough.lock().unwrap();
    *slot = None; // stop the old one first so devices are free
    *slot = Some(audio::start(input, output).map_err(|e| format!("{e:#}"))?);
    Ok(())
}

#[tauri::command]
fn stop_passthrough(state: tauri::State<AppState>) {
    *state.passthrough.lock().unwrap() = None;
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            list_devices,
            start_passthrough,
            stop_passthrough
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
