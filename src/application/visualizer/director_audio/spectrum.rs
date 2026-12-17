//! Native-rate clip features used by the director and its training data.
use super::{Features, Library, OnceLock, Source, ambience};
use crate::{fft, wav};
use std::io::BufReader;

pub(super) const SIZE: usize = 1024;
const BANDS: usize = 32;
const MAX_WINDOWS: usize = 48;

pub(super) fn read_source(library: &Library, source: Source) -> Option<(Vec<f32>, u32)> {
    let (mono, rate, _) = read_window(library, source)?;
    Some((mono, rate))
}

pub(super) fn read_window(
    library: &Library,
    source: Source,
) -> Option<(Vec<f32>, u32, Option<ambience::Observation>)> {
    let sample = library.sample_by_id(source.sample_id)?;
    let (mut mono, stereo) = if let Some(path) = &sample.wav_path {
        let data = read_crop(path, sample, source)?;
        analyze_channels(&data, sample.channels, sample.sample_rate, source)
    } else {
        // Legacy archive and packed samples require their own decoders.
        let pcm = library.read_pcm(source.sample_id).ok()?;
        let left = source.offset as usize * usize::from(pcm.channels);
        let right = left + source.length as usize * usize::from(pcm.channels);
        analyze_channels(
            pcm.samples.get(left..right)?,
            pcm.channels,
            sample.sample_rate,
            source,
        )
    };
    if source.reverse {
        mono.reverse();
    }
    Some((mono, sample.sample_rate, stereo))
}

fn analyze_channels(
    data: &[f32],
    channels: u16,
    rate: u32,
    source: Source,
) -> (Vec<f32>, Option<ambience::Observation>) {
    let stereo =
        if source.recording && channels == 2 && source.channels == [true; 2] && !source.reverse {
            ambience::describe(data, rate)
        } else {
            None
        };
    (downmix(data, channels, source.channels), stereo)
}

fn read_crop(
    path: &std::path::Path,
    sample: &crate::library::Sample,
    source: Source,
) -> Option<Vec<f32>> {
    // Read only the crop, even for an hour-long field recording.
    let mut reader = BufReader::new(std::fs::File::open(path).ok()?);
    let len = reader.get_ref().metadata().ok()?.len();
    let mut layout = wav::read_layout(&mut reader, len).ok()?;
    if layout.spec.sample_rate != sample.sample_rate
        || layout.spec.channels != sample.channels
        || layout.frames() < u64::from(source.offset) + u64::from(source.length)
    {
        return None;
    }
    layout.data_offset += u64::from(source.offset) * layout.frame_bytes();
    layout.data_bytes = u64::from(source.length) * layout.frame_bytes();
    let mut data = Vec::with_capacity(source.length as usize * usize::from(sample.channels));
    wav::visit_samples(&mut reader, &layout, |x| {
        data.push(x.clamp(-1.0, 1.0));
        Ok(())
    })
    .ok()?;
    Some(data)
}

pub(super) fn downmix(samples: &[f32], count: u16, enabled: [bool; 2]) -> Vec<f32> {
    if count == 1 {
        return samples.to_vec();
    }
    samples
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| match enabled {
            [true, true] => (pair[0] + pair[1]) * 0.5,
            [true, false] => pair[0],
            _ => pair[1],
        })
        .collect()
}

fn hann() -> &'static [f32; SIZE] {
    static TAPER: OnceLock<[f32; SIZE]> = OnceLock::new();
    TAPER.get_or_init(|| {
        std::array::from_fn(|i| {
            let phase = std::f64::consts::TAU * i as f64 / (SIZE - 1) as f64;
            (0.5 - 0.5 * phase.cos()) as f32
        })
    })
}

pub(super) fn transform(mono: &[f32]) -> ([f32; SIZE], [f32; SIZE]) {
    static TWIDDLES: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
    let taper = hann();
    let twiddles = TWIDDLES.get_or_init(|| fft::twiddles(SIZE));
    let mut re = std::array::from_fn(|i| mono[i] * taper[i]);
    let mut im = [0.0; SIZE];
    fft::fft(&mut re, &mut im, twiddles);
    (re, im)
}

pub(super) fn describe(mono: &[f32], rate: u32) -> Option<Features> {
    let count = (mono.len() / SIZE).min(MAX_WINDOWS);
    if count == 0 || !mono.iter().all(|v| v.is_finite()) {
        return None;
    }
    let bins = frequency_bins(rate);
    let mut peaks = vec![[0.0_f32; BANDS]; count];
    for (j, row) in peaks.iter_mut().enumerate() {
        let start = j * (mono.len() - SIZE) / (count - 1).max(1);
        let (re, im) = transform(&mono[start..]);
        for &(k, band) in &bins {
            row[band] = row[band].max(re[k].hypot(im[k]));
        }
    }
    normalize(peaks)
}

fn frequency_bins(rate: u32) -> Vec<(usize, usize)> {
    (1..=SIZE / 2)
        .filter_map(|k| {
            let hz = k as f64 * f64::from(rate) / SIZE as f64;
            (62.5..16_000.0)
                .contains(&hz)
                .then(|| (k, (4.0 * (hz / 62.5).log2()) as usize))
        })
        .collect()
}

fn normalize(mut peaks: Vec<[f32; BANDS]>) -> Option<Features> {
    let largest = peaks.iter().flatten().copied().fold(0.0, f32::max);
    if largest < 0.001 {
        return None;
    }
    let mut result = [0.0; 64];
    let count = peaks.len() as f32;
    for row in &mut peaks {
        for (i, peak) in row.iter_mut().enumerate() {
            *peak = (1.0 + 0.25 * (*peak / largest).max(1e-4).log10()).max(0.0);
            result[i] += *peak / count;
        }
    }
    for row in peaks {
        for (i, peak) in row.iter().enumerate() {
            result[i + BANDS] += (peak - result[i]).powi(2) / count;
        }
    }
    for std in &mut result[BANDS..] {
        *std = std.sqrt();
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectrum_uses_native_rate_and_population_deviation() {
        let mut signal: Vec<_> = (0..SIZE)
            .map(|i| (std::f64::consts::TAU * 375.0 * i as f64 / 48000.0).sin() as f32)
            .collect();
        let values = describe(&signal, 48_000).unwrap();
        assert_eq!(values[10], 1.0);
        assert!(values.iter().enumerate().all(|(i, &x)| i == 10 || x < 1.0));
        assert_eq!(values[42], 0.0);
        signal.resize(2 * SIZE, 0.0);
        let values = describe(&signal, 48_000).unwrap();
        assert_eq!(values[10], 0.5);
        assert_eq!(values[42], 0.5);
    }

    #[test]
    fn four_second_source_agrees_with_training_features() {
        let signal: Vec<_> = (0..192_000)
            .map(|i| (std::f64::consts::TAU * 375.0 * i as f64 / 48_000.0).sin() as f32)
            .collect();
        let values = describe(&signal, 48_000).unwrap();
        for (start, reference) in [
            (7, [0.021879, 0.128496, 0.924901, 1.0, 0.924901, 0.021942]),
            (39, [0.003696, 0.001192, 0.000001, 0.0, 0.000001, 0.001723]),
        ] {
            for (value, expected) in values[start..].iter().zip(reference) {
                assert!((*value - expected).abs() < 0.0001, "{value} != {expected}");
            }
        }
    }

    #[test]
    fn silence_and_disabled_channels_produce_no_evidence() {
        assert!(describe(&[0.0; SIZE], 48_000).is_none());
        assert!(describe(&[0.5; SIZE - 1], 48_000).is_none());
        assert_eq!(downmix(&[0.5, 0.0], 2, [false, true]), [0.0]);
        assert_eq!(downmix(&[0.5, 0.0], 2, [true, true]), [0.25]);
    }
}
