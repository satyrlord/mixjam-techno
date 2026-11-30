//! Shared radix-2 fast Fourier transform and Hann window helpers.

/// Build a periodic Hann window of `size` samples.
pub(crate) fn hann_window(size: usize) -> Vec<f32> {
    (0..size)
        .map(|n| {
            let phase = std::f64::consts::TAU * n as f64 / size as f64;
            (0.5 - 0.5 * phase.cos()) as f32
        })
        .collect()
}

/// Build the twiddle factors `(cos, sin)` of `-2 * pi * k / size` for `k < size / 2`.
pub(crate) fn twiddles(size: usize) -> Vec<(f32, f32)> {
    (0..size / 2)
        .map(|k| {
            let (sin, cos) = (-std::f64::consts::TAU * k as f64 / size as f64).sin_cos();
            (cos as f32, sin as f32)
        })
        .collect()
}

/// In-place bit-reversal permutation for a power-of-two transform.
fn bit_reverse(real: &mut [f32], imaginary: &mut [f32]) {
    let size = real.len();
    let mut j = 0;
    for i in 1..size {
        let mut bit = size >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            real.swap(i, j);
            imaginary.swap(i, j);
        }
    }
}

/// An in-place radix-2 transform of a power-of-two length, with the
/// factors of that length from [`twiddles`].
pub(crate) fn fft(real: &mut [f32], imaginary: &mut [f32], twiddles: &[(f32, f32)]) {
    let size = real.len();
    bit_reverse(real, imaginary);
    let mut length = 2;
    while length <= size {
        let half = length / 2;
        let stride = size / length;
        for start in (0..size).step_by(length) {
            for k in 0..half {
                let (cos, sin) = twiddles[k * stride];
                let (a, b) = (start + k, start + k + half);
                let t_real = real[b] * cos - imaginary[b] * sin;
                let t_imaginary = real[b] * sin + imaginary[b] * cos;
                real[b] = real[a] - t_real;
                imaginary[b] = imaginary[a] - t_imaginary;
                real[a] += t_real;
                imaginary[a] += t_imaginary;
            }
        }
        length <<= 1;
    }
}
