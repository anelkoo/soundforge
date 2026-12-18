//! Audio engine: mic -> effects -> mix with soundboard -> main output (virtual cable)
//! plus an optional monitor output (headphones).

use crate::dsp::{Fx, FxParams, Lin};
use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ringbuf::{traits::*, HeapRb};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Devices {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub default_output: Option<String>,
}

pub fn list_devices() -> Result<Devices> {
    let host = cpal::default_host();
    let names = |it: Box<dyn Iterator<Item = cpal::Device>>| {
        // Windows can report two devices with the same name; the UI keys lists by name.
        let mut v = Vec::new();
        for n in it.filter_map(|d| name_of(&d)) {
            if !v.contains(&n) {
                v.push(n);
            }
        }
        v
    };
    Ok(Devices {
        inputs: names(Box::new(host.input_devices()?)),
        outputs: names(Box::new(host.output_devices()?)),
        default_output: host.default_output_device().and_then(|d| name_of(&d)),
    })
}

fn name_of(d: &cpal::Device) -> Option<String> {
    d.description().ok().map(|x| x.name().to_string())
}

pub fn find(devices: impl Iterator<Item = cpal::Device>, name: &str) -> Result<cpal::Device> {
    devices
        .into_iter()
        .find(|d| name_of(d).as_deref() == Some(name))
        .ok_or_else(|| anyhow!("Gerät nicht gefunden: {name}"))
}

/// Mixer settings that can change while the engine runs.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Mix {
    pub mic_gain: f32,
    /// Noise gate threshold (linear peak), 0 = off.
    pub gate: f32,
    pub sounds_volume: f32,
    /// Send the voice to the main output at all.
    pub voice_on: bool,
    pub monitor_voice: bool,
    pub monitor_sounds: bool,
}

impl Default for Mix {
    fn default() -> Self {
        Self {
            mic_gain: 1.0,
            gate: 0.0,
            sounds_volume: 1.0,
            voice_on: true,
            monitor_voice: false,
            monitor_sounds: true,
        }
    }
}

pub enum Cmd {
    /// Plays data[start..end]; the file itself stays whole.
    Play { id: String, data: Arc<Vec<f32>>, vol: f32, start: usize, end: usize },
    Stop(String),
    StopAll,
    Fx(FxParams),
    FxOn(bool),
    Mix(Mix),
}

struct Voice {
    id: String,
    data: Arc<Vec<f32>>,
    pos: usize,
    end: usize,
    vol: f32,
}

/// Handle to the running engine. Dropping it stops the audio thread.
pub struct Engine {
    tx: mpsc::Sender<Cmd>,
    _stop: mpsc::Sender<()>,
    pub rate: u32,
    /// Peak of the processed voice, as f32 bits, for the level meter.
    level: Arc<AtomicU32>,
}

impl Engine {
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }

    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.swap(0, Ordering::Relaxed))
    }
}

pub struct Setup {
    pub input: String,
    pub output: String,
    pub monitor: Option<String>,
    pub mix: Mix,
    pub fx: FxParams,
    pub fx_on: bool,
}

/// cpal streams are not Send, so they live on their own thread until the handle is dropped.
pub fn start(setup: Setup) -> Result<Engine> {
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::channel();
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let level = Arc::new(AtomicU32::new(0));
    let lvl = level.clone();

    thread::spawn(move || match build(setup, cmd_rx, lvl) {
        Ok((streams, rate)) => {
            let _ = ready_tx.send(Ok(rate));
            let _ = stop_rx.recv();
            drop(streams);
        }
        Err(e) => {
            let _ = ready_tx.send(Err(e));
        }
    });

    let rate = ready_rx.recv().context("Audio-Thread abgestürzt")??;
    Ok(Engine { tx: cmd_tx, _stop: stop_tx, rate, level })
}

fn build(setup: Setup, rx: mpsc::Receiver<Cmd>, level: Arc<AtomicU32>) -> Result<(Vec<cpal::Stream>, u32)> {
    let host = cpal::default_host();
    let in_dev = find(host.input_devices()?, &setup.input)?;
    let out_dev = find(host.output_devices()?, &setup.output)?;

    let in_cfg: cpal::StreamConfig = in_dev.default_input_config()?.into();
    let out_cfg: cpal::StreamConfig = out_dev.default_output_config()?.into();
    let rate = out_cfg.sample_rate;
    let in_ch = in_cfg.channels as usize;
    let out_ch = out_cfg.channels as usize;
    let err = |e| eprintln!("audio stream error: {e}");
    let mut streams = Vec::new();

    // Mic -> ring buffer, resampled to the engine rate. Primed with 20 ms of silence against jitter.
    let (mut mic_prod, mut mic_cons) = HeapRb::<f32>::new(rate as usize / 5).split();
    for _ in 0..rate / 50 {
        let _ = mic_prod.try_push(0.0);
    }
    let mut mic_rs = Lin::new(in_cfg.sample_rate, rate);
    streams.push(in_dev.build_input_stream(
        in_cfg,
        move |data: &[f32], _| {
            for frame in data.chunks(in_ch) {
                let mono = frame.iter().sum::<f32>() / in_ch as f32;
                mic_rs.push(mono, |y| {
                    let _ = mic_prod.try_push(y);
                });
            }
        },
        err,
        None,
    )?);

    // Optional monitor output, fed from the main callback.
    let mut monitor = None;
    if let Some(name) = setup.monitor.filter(|m| !m.is_empty()) {
        let dev = find(host.output_devices()?, &name)?;
        let cfg: cpal::StreamConfig = dev.default_output_config()?.into();
        let ch = cfg.channels as usize;
        let (mut prod, mut cons) = HeapRb::<f32>::new(cfg.sample_rate as usize / 5).split();
        for _ in 0..cfg.sample_rate / 50 {
            let _ = prod.try_push(0.0);
        }
        monitor = Some((prod, Lin::new(rate, cfg.sample_rate)));
        streams.push(dev.build_output_stream(
            cfg,
            move |data: &mut [f32], _| {
                for frame in data.chunks_mut(ch) {
                    frame.fill(cons.try_pop().unwrap_or(0.0));
                }
            },
            err,
            None,
        )?);
    }

    let mut fx = Fx::new(rate);
    fx.set(setup.fx);
    let mut fx_on = setup.fx_on;
    let mut mix = setup.mix;
    let mut voices: Vec<Voice> = Vec::with_capacity(64);
    let mut gate_env = 0.0f32;
    let mut gate_gain = 1.0f32;

    streams.push(out_dev.build_output_stream(
        out_cfg,
        move |data: &mut [f32], _| {
            while let Ok(c) = rx.try_recv() {
                match c {
                    Cmd::Play { id, data, vol, start, end } => {
                        if voices.len() >= 64 {
                            voices.remove(0);
                        }
                        let end = end.min(data.len());
                        voices.push(Voice { id, data, pos: start, end, vol });
                    }
                    Cmd::Stop(id) => voices.retain(|v| v.id != id),
                    Cmd::StopAll => voices.clear(),
                    Cmd::Fx(p) => fx.set(p),
                    Cmd::FxOn(on) => fx_on = on,
                    Cmd::Mix(m) => mix = m,
                }
            }
            let mut peak = 0.0f32;
            for frame in data.chunks_mut(out_ch) {
                let mut v = mic_cons.try_pop().unwrap_or(0.0) * mix.mic_gain;
                if mix.gate > 0.0 {
                    gate_env = v.abs().max(gate_env * 0.9995);
                    let target = if gate_env > mix.gate { 1.0 } else { 0.0 };
                    gate_gain += (target - gate_gain) * 0.005;
                    v *= gate_gain;
                }
                if fx_on {
                    v = fx.run(v);
                }
                if !mix.voice_on {
                    v = 0.0;
                }
                peak = peak.max(v.abs());

                let mut s = 0.0;
                voices.retain_mut(|vo| match vo.data.get(vo.pos).filter(|_| vo.pos < vo.end) {
                    Some(x) => {
                        s += x * vo.vol;
                        vo.pos += 1;
                        true
                    }
                    None => false,
                });
                s *= mix.sounds_volume;

                frame.fill((v + s).clamp(-1.0, 1.0));

                if let Some((prod, rs)) = monitor.as_mut() {
                    let m = if mix.monitor_voice { v } else { 0.0 } + if mix.monitor_sounds { s } else { 0.0 };
                    rs.push(m.clamp(-1.0, 1.0), |y| {
                        let _ = prod.try_push(y);
                    });
                }
            }
            let old = f32::from_bits(level.load(Ordering::Relaxed));
            if peak > old {
                level.store(peak.to_bits(), Ordering::Relaxed);
            }
        },
        err,
        None,
    )?);

    for s in &streams {
        s.play()?;
    }
    Ok((streams, rate))
}
