use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ringbuf::{traits::*, HeapRb};
use serde::Serialize;
use std::sync::mpsc;
use std::thread;

#[derive(Serialize)]
pub struct Devices {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

pub fn list_devices() -> Result<Devices> {
    let host = cpal::default_host();
    let names = |it: Box<dyn Iterator<Item = cpal::Device>>| {
        it.filter_map(|d| name_of(&d)).collect::<Vec<_>>()
    };
    Ok(Devices {
        inputs: names(Box::new(host.input_devices()?)),
        outputs: names(Box::new(host.output_devices()?)),
    })
}

fn name_of(d: &cpal::Device) -> Option<String> {
    d.description().ok().map(|x| x.name().to_string())
}

fn find(devices: impl Iterator<Item = cpal::Device>, name: &str) -> Result<cpal::Device> {
    devices
        .into_iter()
        .find(|d| name_of(d).as_deref() == Some(name))
        .ok_or_else(|| anyhow!("device not found: {name}"))
}

/// Handle to a running passthrough. Dropping it stops the audio thread.
pub struct Passthrough {
    stop: mpsc::Sender<()>,
}

impl Drop for Passthrough {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}

/// Routes the input device to the output device. cpal streams are not Send,
/// so they live on their own thread until the handle is dropped.
pub fn start(input: String, output: String) -> Result<Passthrough> {
    let (stop_tx, stop_rx) = mpsc::channel();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<()>>();

    thread::spawn(move || {
        let streams = build(&input, &output);
        match streams {
            Ok(s) => {
                let _ = ready_tx.send(Ok(()));
                let _ = stop_rx.recv();
                drop(s);
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e));
            }
        }
    });

    ready_rx.recv().context("audio thread died")??;
    Ok(Passthrough { stop: stop_tx })
}

fn build(input: &str, output: &str) -> Result<(cpal::Stream, cpal::Stream)> {
    let host = cpal::default_host();
    let in_dev = find(host.input_devices()?, input)?;
    let out_dev = find(host.output_devices()?, output)?;

    let in_cfg: cpal::StreamConfig = in_dev.default_input_config()?.into();
    let out_cfg: cpal::StreamConfig = out_dev.default_output_config()?.into();
    // shortcut: no resampling yet (rubato comes with phase 2)
    if in_cfg.sample_rate != out_cfg.sample_rate {
        return Err(anyhow!(
            "sample rates differ ({:?} vs {:?}); set both devices to the same rate in Windows sound settings",
            in_cfg.sample_rate,
            out_cfg.sample_rate
        ));
    }
    let in_ch = in_cfg.channels as usize;
    let out_ch = out_cfg.channels as usize;

    // ~100 ms of mono buffer, primed with 20 ms of silence to absorb jitter
    let rate = out_cfg.sample_rate as usize;
    let (mut prod, mut cons) = HeapRb::<f32>::new(rate / 10).split();
    for _ in 0..rate / 50 {
        let _ = prod.try_push(0.0);
    }

    let err = |e| eprintln!("audio stream error: {e}");

    let in_stream = in_dev.build_input_stream(
        in_cfg,
        move |data: &[f32], _| {
            for frame in data.chunks(in_ch) {
                let mono = frame.iter().sum::<f32>() / in_ch as f32;
                let _ = prod.try_push(mono);
            }
        },
        err,
        None,
    )?;

    let out_stream = out_dev.build_output_stream(
        out_cfg,
        move |data: &mut [f32], _| {
            for frame in data.chunks_mut(out_ch) {
                let s = cons.try_pop().unwrap_or(0.0);
                frame.fill(s);
            }
        },
        err,
        None,
    )?;

    in_stream.play()?;
    out_stream.play()?;
    Ok((in_stream, out_stream))
}
