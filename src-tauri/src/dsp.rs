//! Mono DSP building blocks: resampler and the voice effect chain.

use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

/// Push-based linear resampler. Good enough for voice and sound effects.
pub struct Lin {
    step: f64,
    pos: f64,
    prev: f32,
}

impl Lin {
    pub fn new(from: u32, to: u32) -> Self {
        Self { step: from as f64 / to as f64, pos: 0.0, prev: 0.0 }
    }

    pub fn push(&mut self, x: f32, mut out: impl FnMut(f32)) {
        while self.pos < 1.0 {
            out(self.prev + (x - self.prev) * self.pos as f32);
            self.pos += self.step;
        }
        self.pos -= 1.0;
        self.prev = x;
    }
}

pub fn resample(data: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return data.to_vec();
    }
    let mut r = Lin::new(from, to);
    let mut v = Vec::with_capacity(data.len() * to as usize / from as usize + 1);
    for &x in data {
        r.push(x, |y| v.push(y));
    }
    v
}

/// Effect settings. A value of 0 switches that effect off.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FxParams {
    /// Semitones, -12..12.
    pub pitch: f32,
    /// High-pass cutoff in Hz.
    pub hp: f32,
    /// Low-pass cutoff in Hz.
    pub lp: f32,
    /// Ring modulator frequency in Hz (robot voice).
    pub robot: f32,
    /// Distortion amount, 0..1.
    pub drive: f32,
    /// Bitcrusher depth in bits, 2..16.
    pub bits: f32,
    pub echo_ms: f32,
    pub echo_feedback: f32,
    pub echo_mix: f32,
    pub reverb_mix: f32,
    /// Room size, 0..1.
    pub reverb_size: f32,
}

#[derive(Default, Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    fn new(high: bool, freq: f32, sr: f32) -> Self {
        let w = 2.0 * PI * freq.clamp(10.0, sr * 0.45) / sr;
        let (s, c) = w.sin_cos();
        let a = s / (2.0 * 0.707);
        let (b0, b1, b2) = if high {
            ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0)
        } else {
            ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0)
        };
        let a0 = 1.0 + a;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: -2.0 * c / a0,
            a2: (1.0 - a) / a0,
            ..Default::default()
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Granular pitch shifter: two delay taps sweep through a short window and crossfade.
struct Pitch {
    buf: Vec<f32>,
    w: usize,
    phase: f32,
    win: f32,
}

impl Pitch {
    fn new(sr: f32) -> Self {
        let win = sr * 0.04;
        Self { buf: vec![0.0; win as usize + 4], w: 0, phase: 0.0, win }
    }

    fn run(&mut self, x: f32, ratio: f32) -> f32 {
        let n = self.buf.len();
        self.buf[self.w] = x;
        let read = |d: f32| {
            let p = (self.w as f32 - d).rem_euclid(n as f32);
            let i = p as usize % n;
            let f = p - p.floor();
            self.buf[i] * (1.0 - f) + self.buf[(i + 1) % n] * f
        };
        let tri = |p: f32| 1.0 - (2.0 * p - 1.0).abs();
        let p2 = (self.phase + 0.5) % 1.0;
        let y = read(self.phase * self.win) * tri(self.phase) + read(p2 * self.win) * tri(p2);
        self.phase = (self.phase + (1.0 - ratio) / self.win).rem_euclid(1.0);
        self.w = (self.w + 1) % n;
        y
    }
}

struct Comb {
    buf: Vec<f32>,
    i: usize,
    store: f32,
}

impl Comb {
    fn run(&mut self, x: f32, fb: f32, damp: f32) -> f32 {
        let y = self.buf[self.i];
        self.store = y * (1.0 - damp) + self.store * damp;
        self.buf[self.i] = x + self.store * fb;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}

struct Allpass {
    buf: Vec<f32>,
    i: usize,
}

impl Allpass {
    fn run(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        self.buf[self.i] = x + b * 0.5;
        self.i = (self.i + 1) % self.buf.len();
        b - x
    }
}

pub struct Fx {
    sr: f32,
    p: FxParams,
    hp: Biquad,
    lp: Biquad,
    pitch: Pitch,
    t: f32,
    echo: Vec<f32>,
    ew: usize,
    combs: Vec<Comb>,
    aps: Vec<Allpass>,
}

impl Fx {
    pub fn new(sr: u32) -> Self {
        let sr = sr as f32;
        let scale = |n: usize| (n as f32 * sr / 44100.0) as usize;
        Self {
            sr,
            p: FxParams::default(),
            hp: Biquad::default(),
            lp: Biquad::default(),
            pitch: Pitch::new(sr),
            t: 0.0,
            echo: vec![0.0; sr as usize + 1],
            ew: 0,
            // Freeverb tunings, scaled to the sample rate.
            combs: [1116, 1188, 1277, 1356]
                .map(|n| Comb { buf: vec![0.0; scale(n)], i: 0, store: 0.0 })
                .into(),
            aps: [556, 441].map(|n| Allpass { buf: vec![0.0; scale(n)], i: 0 }).into(),
        }
    }

    pub fn set(&mut self, p: FxParams) {
        if p.hp > 0.0 {
            self.hp = Biquad::new(true, p.hp, self.sr);
        }
        if p.lp > 0.0 {
            self.lp = Biquad::new(false, p.lp, self.sr);
        }
        self.p = p;
    }

    pub fn run(&mut self, mut x: f32) -> f32 {
        let p = self.p;
        if p.pitch != 0.0 {
            x = self.pitch.run(x, 2f32.powf(p.pitch / 12.0));
        }
        if p.hp > 0.0 {
            x = self.hp.run(x);
        }
        if p.lp > 0.0 {
            x = self.lp.run(x);
        }
        if p.robot > 0.0 {
            self.t = (self.t + p.robot / self.sr) % 1.0;
            x *= (2.0 * PI * self.t).sin() * 1.4;
        }
        if p.drive > 0.0 {
            let g = 1.0 + p.drive * 30.0;
            x = (x * g).tanh() / g.tanh();
        }
        if p.bits > 0.0 {
            let q = 2f32.powf(p.bits.clamp(2.0, 16.0) - 1.0);
            x = (x * q).round() / q;
        }
        if p.echo_mix > 0.0 {
            let n = self.echo.len();
            let d = ((p.echo_ms / 1000.0 * self.sr) as usize).clamp(1, n - 1);
            let y = self.echo[(self.ew + n - d) % n];
            self.echo[self.ew] = x + y * p.echo_feedback.clamp(0.0, 0.95);
            self.ew = (self.ew + 1) % n;
            x += y * p.echo_mix;
        }
        if p.reverb_mix > 0.0 {
            let fb = 0.7 + p.reverb_size.clamp(0.0, 1.0) * 0.28;
            let input = x * 0.03;
            let mut y: f32 = self.combs.iter_mut().map(|c| c.run(input, fb, 0.2)).sum();
            for a in &mut self.aps {
                y = a.run(y);
            }
            x = x * (1.0 - p.reverb_mix * 0.5) + y * p.reverb_mix * 3.0;
        }
        x
    }
}
