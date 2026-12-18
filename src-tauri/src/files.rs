//! Sound files: decoding for playback and recording from mic or desktop audio.

use crate::audio::find;
use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Decodes any supported file to mono f32 samples. Returns (samples, sample rate).
pub fn decode(path: &Path) -> Result<(Vec<f32>, u32)> {
    let file = File::open(path).with_context(|| format!("Datei fehlt: {}", path.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    )?;
    let mut format = probed.format;
    let track = format.default_track().ok_or_else(|| anyhow!("keine Audiospur"))?;
    let track_id = track.id;
    let mut rate = track.codec_params.sample_rate.unwrap_or(48_000);
    let mut dec = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;

    let mut out = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(e.into()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match dec.decode(&packet) {
            Ok(d) => d,
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        let spec = *decoded.spec();
        rate = spec.rate;
        let ch = spec.channels.count();
        let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buf.copy_interleaved_ref(decoded);
        out.extend(buf.samples().chunks(ch).map(|f| f.iter().sum::<f32>() / ch as f32));
    }
    Ok((out, rate))
}

pub struct Recorder {
    stop: Arc<AtomicBool>,
    done: mpsc::Receiver<Result<()>>,
}

impl Recorder {
    /// Stops recording and waits until the WAV file is complete.
    pub fn finish(self) -> Result<()> {
        self.stop.store(true, Ordering::Relaxed);
        self.done.recv().context("Aufnahme-Thread abgestürzt")?
    }
}

/// Records a device to a mono WAV file. `loopback` records what an output device plays.
pub fn record(device: String, loopback: bool, path: PathBuf) -> Result<Recorder> {
    let stop = Arc::new(AtomicBool::new(false));
    let (ready_tx, ready_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let flag = stop.clone();

    thread::spawn(move || {
        let run = || -> Result<()> {
            let host = cpal::default_host();
            let (dev, cfg) = if loopback {
                let d = find(host.output_devices()?, &device)?;
                let c = d.default_output_config()?;
                (d, c)
            } else {
                let d = find(host.input_devices()?, &device)?;
                let c = d.default_input_config()?;
                (d, c)
            };
            let cfg: cpal::StreamConfig = cfg.into();
            let ch = cfg.channels as usize;
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: cfg.sample_rate,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            };
            let mut wav = hound::WavWriter::create(&path, spec)?;
            let (tx, rx) = mpsc::channel::<Vec<f32>>();
            let stream = dev.build_input_stream(
                cfg,
                move |data: &[f32], _| {
                    let _ = tx.send(data.chunks(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect());
                },
                |e| eprintln!("record stream error: {e}"),
                None,
            )?;
            stream.play()?;
            let _ = ready_tx.send(Ok(()));
            while !flag.load(Ordering::Relaxed) {
                if let Ok(chunk) = rx.recv_timeout(Duration::from_millis(50)) {
                    for s in chunk {
                        wav.write_sample(s)?;
                    }
                }
            }
            drop(stream);
            for chunk in rx.try_iter() {
                for s in chunk {
                    wav.write_sample(s)?;
                }
            }
            wav.finalize()?;
            Ok(())
        };
        let result = run();
        if let Err(e) = &result {
            let _ = ready_tx.send(Err(anyhow!("{e:#}")));
        }
        let _ = done_tx.send(result);
    });

    ready_rx.recv().context("Aufnahme-Thread abgestürzt")??;
    Ok(Recorder { stop, done: done_rx })
}
