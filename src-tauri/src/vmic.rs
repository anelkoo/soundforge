//! Linux: a virtual microphone made from PulseAudio/PipeWire modules, so no extra driver is needed.
//! Soundforge plays into the "Soundforge-Output" sink; other apps record from "Soundforge-Mic".

use std::process::Command;
use std::sync::Mutex;

static MODULES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn pactl(args: &[&str]) -> Option<String> {
    let out = Command::new("pactl").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn setup() {
    let Some(sinks) = pactl(&["list", "short", "sinks"]) else {
        eprintln!("pactl not found: no virtual microphone (install pulseaudio-utils or pipewire-pulse)");
        return;
    };
    if sinks.contains("soundforge_out") {
        return; // still there from a previous run that did not exit cleanly: reuse it
    }
    let mut modules = MODULES.lock().unwrap();
    let steps: [&[&str]; 2] = [
        &[
            "load-module",
            "module-null-sink",
            "sink_name=soundforge_out",
            "sink_properties=device.description=Soundforge-Output",
        ],
        &[
            "load-module",
            "module-remap-source",
            "master=soundforge_out.monitor",
            "source_name=soundforge_mic",
            "source_properties=device.description=Soundforge-Mic",
        ],
    ];
    for args in steps {
        match pactl(args) {
            Some(id) => modules.push(id),
            None => eprintln!("pactl {} failed", args[1]),
        }
    }
}

pub fn teardown() {
    for id in MODULES.lock().unwrap().drain(..).rev() {
        pactl(&["unload-module", &id]);
    }
}
