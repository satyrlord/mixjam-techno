use super::bands::BandAnalyzer;
use super::worker::{Heard, Step, WorkerState};
use super::*;
use crate::audio::flight::{Flight, Tap, Writer};
use crate::engine::Section;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn sine_interleaved(freq_hz: f32, sample_rate: u32, frames: usize, amp: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * 2);
    for n in 0..frames {
        let phase = std::f32::consts::TAU * freq_hz * n as f32 / sample_rate as f32;
        let s = amp * phase.sin();
        out.push(s);
        out.push(s);
    }
    out
}

struct Lcg(u64);

impl Lcg {
    fn next_u32(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 32) as u32
    }

    fn next_unit(&mut self) -> f32 {
        (self.next_u32() as f64 / u32::MAX as f64 * 2.0 - 1.0) as f32
    }
}

fn white_noise(frames: usize, seed: u64, amp: f32) -> Vec<f32> {
    let mut rng = Lcg(seed);
    let mut out = Vec::with_capacity(frames * 2);
    for _ in 0..frames {
        let s = amp * rng.next_unit();
        out.push(s);
        out.push(s);
    }
    out
}

/// Generate noise shaped with `slope_db_per_oct` PSD (0 = white, -3.01 = pink)
/// by synthesizing a clean multi-bin harmonic spectrum at exact spacing.
fn shaped_noise_bed(sample_rate: u32, frames: usize, slope_db_per_oct: f32, seed: u64) -> Vec<f32> {
    // Spectral shaping on `ACCUM_FFT_SIZE` blocks via overlap-add is not needed:
    // direct FFT-domain synthesis of a full `frames` power-of-two buffer gives
    // exact slope and uncorrelated random phases.
    assert!(frames.is_power_of_two());
    let mut rng = Lcg(seed ^ 0x9e37_79b9);
    let mut real = vec![0.0_f32; frames];
    let mut imag = vec![0.0_f32; frames];
    let bin_hz = sample_rate as f32 / frames as f32;
    for k in 1..frames / 2 {
        let f = k as f32 * bin_hz;
        if f < 20.0 || f > 20_000.0 {
            continue;
        }
        let db = slope_db_per_oct * (f / 1000.0).log2() - 28.0;
        let mag = 10.0_f32.powf(db / 20.0) * (frames as f32 * 0.15);
        let angle = std::f32::consts::TAU * (rng.next_unit() * 0.5 + 0.5);
        real[k] = mag * angle.cos();
        imag[k] = mag * angle.sin();
        real[frames - k] = real[k];
        imag[frames - k] = -imag[k];
    }
    let tw = crate::fft::twiddles(frames);
    // Inverse DFT via conjugated forward FFT.
    for x in &mut imag {
        *x = -*x;
    }
    crate::fft::fft(&mut real, &mut imag, &tw);
    let scale = 1.0 / frames as f32;
    let mut out = Vec::with_capacity(frames * 2);
    for r in real {
        let s = (r * scale).clamp(-0.95, 0.95);
        out.push(s);
        out.push(s);
    }
    out
}

fn write_sine(writer: &mut Writer, freq_hz: f32, (left, right): (f32, f32)) {
    let sine = sine_interleaved(freq_hz, BENCH_RATE, ACCUM_FFT_SIZE, 1.0);
    for [to_left, to_right] in sine.as_chunks().0 {
        for sample in [to_left * left, to_right * right] {
            writer.sample(Some(sample), sample);
        }
    }
    writer.finish(0);
}

/// A worker state with a ring of its own, driven without the thread.
struct Bench {
    state: WorkerState,
    flight: Arc<Flight>,
    writer: Writer,
}

const BENCH_RATE: u32 = 48_000;

impl Bench {
    fn new(config: AnalyzerConfig) -> Self {
        let flight = Flight::new(2, BENCH_RATE);
        let writer = flight.writer();
        Self {
            state: WorkerState::new(config),
            flight,
            writer,
        }
    }

    fn transport(&mut self, playing_mix: bool, epoch: u32) -> Step {
        self.state.handle_message(WorkerMessage::Transport {
            playing_mix,
            master_run: epoch,
            analysis_epoch: epoch,
            flight: Some(Arc::clone(&self.flight)),
        })
    }

    /// Play a block of a sine, as `(left, right)` gains of it, and look at it.
    fn play(&mut self, freq_hz: f32, (left, right): (f32, f32)) -> Heard {
        write_sine(&mut self.writer, freq_hz, (left, right));
        self.state.poll_audio()
    }

    fn frames(&mut self) -> u64 {
        self.state.build_snapshot().frames_analyzed
    }
}

mod bands_and_clock;
mod spectrum;
mod worker_tests;
