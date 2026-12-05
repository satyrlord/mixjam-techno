//! Tests of the reverb: its lines, retiming, and tail.
use super::*;

fn neutral() -> Aetherform {
    Aetherform {
        character: ReverbCharacter::Natural,
        pre_delay_ms: 0.0,
        mod_depth_percent: 0.0,
        duck_amount_percent: 0.0,
        output_db: 0.0,
        low_cut_hz: 20.0,
        high_cut_hz: 20_000.0,
        ..Aetherform::default()
    }
}

fn reverb(settings: &Aetherform) -> Core {
    let mut core = Core::new();
    core.set(settings, 0.0);
    core.settle();
    core
}

/// Energy in 50 ms windows after an impulse, in dB.
fn decay_curve(core: &mut Core, seconds: f64) -> Vec<f64> {
    let window = 2205;
    let frames = (seconds * RATE) as usize;
    let mut curve = Vec::new();
    let mut sum = 0.0;
    for i in 0..frames {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = core.process(x, x);
        assert!(l.is_finite() && r.is_finite());
        sum += l * l + r * r;
        if (i + 1) % window == 0 {
            curve.push(10.0 * (sum + 1e-30).log10());
            sum = 0.0;
        }
    }
    curve
}

/// The time to fall 60 dB, from the slope between -5 and -25 dB below
/// the curve's peak.
fn rt60(curve: &[f64]) -> f64 {
    let peak = curve.iter().cloned().fold(f64::MIN, f64::max);
    let at = |drop: f64| curve.iter().rposition(|v| *v >= peak - drop).unwrap() as f64;
    let (a, b) = (at(5.0), at(25.0));
    (b - a) * 0.05 * 60.0 / 20.0
}

mod decay_and_retime;
mod spectral_and_shimmer;
