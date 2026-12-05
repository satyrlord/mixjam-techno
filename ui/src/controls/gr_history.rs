//! Peak gain-reduction history for Dynamics scopes.
use std::time::Duration;

/// A gap in readings longer than this starts a new history.
pub(super) const GR_STALE_SECONDS: f64 = 0.5;

/// Fixed-length ring history of gain-reduction readings across `CH` channels.
#[derive(Clone)]
pub(in super::super) struct GrHistory<const N: usize, const CH: usize> {
    pub(in super::super) samples: [[f32; N]; CH],
    pending: [f32; CH],
    run: Option<u32>,
    next: f64,
    /// The time of the last reading. A window that comes back after a gap,
    /// such as a return to its track or switching tabs, starts a new history.
    seen: Option<f64>,
}

impl<const N: usize, const CH: usize> Default for GrHistory<N, CH> {
    fn default() -> Self {
        Self {
            samples: [[0.0; N]; CH],
            pending: [0.0; CH],
            run: None,
            next: 0.0,
            seen: None,
        }
    }
}

impl<const N: usize, const CH: usize> GrHistory<N, CH> {
    /// Record a new reading at `now`, advancing the trace at most once per `interval`.
    /// Resets when `run` changes or after a gap exceeding [`GR_STALE_SECONDS`].
    pub(in super::super) fn record(
        &mut self,
        run: u32,
        peaks: [f32; CH],
        now: f64,
        interval: Duration,
    ) {
        let stale = self.seen.is_some_and(|seen| now - seen > GR_STALE_SECONDS);
        if self.run != Some(run) || stale {
            *self = Self {
                run: Some(run),
                ..Self::default()
            };
        }
        self.seen = Some(now);
        for (pending, peak) in self.pending.iter_mut().zip(peaks) {
            *pending = pending.max(peak);
        }
        if now >= self.next {
            for (samples, peak) in self.samples.iter_mut().zip(self.pending) {
                samples.copy_within(1.., 0);
                samples[N - 1] = peak;
            }
            self.pending = [0.0; CH];
            self.next = now + interval.as_secs_f64();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GR_STALE_SECONDS, GrHistory};
    use std::time::Duration;

    #[test]
    fn stale_gap_resets_history() {
        let mut history = GrHistory::<8, 1>::default();
        let step = Duration::from_millis(60);
        history.record(1, [4.0], 0.0, step);
        history.record(1, [2.0], 0.06, step);
        assert_eq!(history.samples[0][6..], [4.0, 2.0]);

        history.record(1, [1.0], 0.06 + GR_STALE_SECONDS + 0.01, step);
        assert_eq!(history.samples[0][..7], [0.0; 7]);
        assert_eq!(history.samples[0][7], 1.0);
    }
}
