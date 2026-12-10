//! Echo subtractor — performs linear echo cancellation using adaptive filters.
//!
//! The Subtractor uses two adaptive FIR filters per capture channel:
//! - A "refined" filter that produces the primary echo estimate
//! - A "coarse" (shadow) filter that tracks the refined filter and is used
//!   to detect divergence
//!
//! Ported from `modules/audio_processing/aec3/subtractor.h/cc`.

use crate::adaptive_fir_filter::AdaptiveFirFilter;
use crate::adaptive_fir_filter_erl::compute_erl;
use crate::aec_state::AecState;
use crate::aec3_fft::{Aec3Fft, Window};
use crate::block::Block;
use crate::coarse_filter_update_gain::CoarseFilterUpdateGain;
use crate::common::{
    BLOCK_SIZE, FFT_LENGTH, FFT_LENGTH_BY_2, FFT_LENGTH_BY_2_PLUS_1, get_time_domain_length,
};
use crate::config::{EchoCanceller3Config, FilterComparison};
use crate::echo_path_variability::{DelayAdjustment, EchoPathVariability};
use crate::fft_data::FftData;
use crate::refined_filter_update_gain::{FilterUpdateContext, RefinedFilterUpdateGain};
use crate::render_buffer::RenderBuffer;
use crate::render_signal_analyzer::RenderSignalAnalyzer;
use crate::subtractor_output::{Compared, SubtractorOutput, smoothed};

/// Computes prediction error: e = y - IFFT(S)[second_half] * scale.
fn prediction_error(
    fft: &Aec3Fft,
    s: &FftData,
    y: &[f32],
    e: &mut [f32; BLOCK_SIZE],
    s_out: Option<&mut [f32; BLOCK_SIZE]>,
) {
    let mut tmp = [0.0f32; FFT_LENGTH];
    fft.ifft(s, &mut tmp);
    const SCALE: f32 = 1.0 / FFT_LENGTH_BY_2 as f32;
    for k in 0..BLOCK_SIZE {
        e[k] = y[k] - tmp[k + FFT_LENGTH_BY_2] * SCALE;
    }
    if let Some(s_out) = s_out {
        for k in 0..BLOCK_SIZE {
            s_out[k] = SCALE * tmp[k + FFT_LENGTH_BY_2];
        }
    }
}

/// Rescales the filter output and recomputes the error.
fn scale_filter_output(y: &[f32], factor: f32, e: &mut [f32], s: &mut [f32]) {
    debug_assert_eq!(y.len(), e.len());
    debug_assert_eq!(y.len(), s.len());
    for ((&y_k, e_k), s_k) in y.iter().zip(e.iter_mut()).zip(s.iter_mut()) {
        *s_k *= factor;
        *e_k = y_k - *s_k;
    }
}

/// Estimates filter misadjustment and recommends scaling when the
/// prediction error energy is much larger than the microphone signal energy.
#[derive(Debug)]
struct FilterMisadjustmentEstimator {
    n_blocks: i32,
    n_blocks_acum: i32,
    e2_acum: f32,
    y2_acum: f32,
    inv_misadjustment: f32,
    overhang: i32,
}

impl FilterMisadjustmentEstimator {
    fn new() -> Self {
        Self {
            n_blocks: 4,
            n_blocks_acum: 0,
            e2_acum: 0.0,
            y2_acum: 0.0,
            inv_misadjustment: 0.0,
            overhang: 0,
        }
    }

    fn update(&mut self, output: &SubtractorOutput) {
        self.e2_acum += output.e2_refined_sum;
        self.y2_acum += output.y2;
        self.n_blocks_acum += 1;
        if self.n_blocks_acum == self.n_blocks {
            if self.y2_acum > self.n_blocks as f32 * 200.0 * 200.0 * BLOCK_SIZE as f32 {
                let update = self.e2_acum / self.y2_acum;
                if self.e2_acum > self.n_blocks as f32 * 7500.0 * 7500.0 * BLOCK_SIZE as f32 {
                    // Duration equal to block_size_ms * n_blocks * 4.
                    self.overhang = 4;
                } else {
                    self.overhang = (self.overhang - 1).max(0);
                }

                if update < self.inv_misadjustment || self.overhang > 0 {
                    self.inv_misadjustment += 0.1 * (update - self.inv_misadjustment);
                }
            }
            self.e2_acum = 0.0;
            self.y2_acum = 0.0;
            self.n_blocks_acum = 0;
        }
    }

    fn get_misadjustment(&self) -> f32 {
        debug_assert!(self.inv_misadjustment > 0.0);
        // Compute 2 / sqrt(inv_misadjustment) as the step-size adjustment.
        2.0 / self.inv_misadjustment.sqrt()
    }

    fn is_adjustment_needed(&self) -> bool {
        self.inv_misadjustment > 10.0
    }

    fn reset(&mut self) {
        self.e2_acum = 0.0;
        self.y2_acum = 0.0;
        self.n_blocks_acum = 0;
        self.inv_misadjustment = 0.0;
        self.overhang = 0;
    }
}

/// Pyr's addition: what's kept from block to block for comparing the two filters (see
/// `config::FilterComparison`): the microphone's power, the two filters' errors, and the
/// larger of their echo estimates.
#[derive(Debug, Clone, Copy, Default)]
struct Kept {
    y2: f32,
    e2_refined: f32,
    e2_coarse: f32,
    s2: f32,
}

/// Pyr's addition: the two filters compared over the last blocks, and the margins the
/// comparisons take while the near end is active, the microphone holding a good deal more
/// than the filters' echo estimate (see `config::FilterComparison`).
///
/// `as_webrtc`: the clocks are taken to run apart (see `Filter::clock_drift_length_blocks`):
/// this block's own figures and WebRTC's margins, as if nothing were set.
fn compare(
    cmp: &FilterComparison,
    as_webrtc: bool,
    kept: &mut Kept,
    output: &SubtractorOutput,
) -> Compared {
    kept.y2 = smoothed(cmp.smoothing, kept.y2, output.y2);
    kept.e2_refined = smoothed(cmp.smoothing, kept.e2_refined, output.e2_refined_sum);
    kept.e2_coarse = smoothed(cmp.smoothing, kept.e2_coarse, output.e2_coarse_sum);
    kept.s2 = smoothed(
        cmp.smoothing,
        kept.s2,
        output.s2_refined.max(output.s2_coarse),
    );
    let stock = Compared::default();
    if as_webrtc {
        return Compared {
            y2: output.y2,
            e2_refined: output.e2_refined_sum,
            e2_coarse: output.e2_coarse_sum,
            ..stock
        };
    }
    let near = cmp.nearend_ratio > 0.0 && kept.y2 > cmp.nearend_ratio * kept.s2;
    Compared {
        smoothing: cmp.smoothing,
        y2: kept.y2,
        e2_refined: kept.e2_refined,
        e2_coarse: kept.e2_coarse,
        diverged_margin: if near {
            cmp.diverged_margin
        } else {
            stock.diverged_margin
        },
        coarse_output_margin: if near {
            cmp.coarse_output_margin
        } else {
            stock.coarse_output_margin
        },
        refined_off_margin: if near {
            cmp.refined_off_margin
        } else {
            stock.refined_off_margin
        },
    }
}

/// Pyr's addition: how long the clocks are taken to run apart after AEC3 last found them to
/// (see `Filter::clock_drift_length_blocks`): five minutes of blocks.
const CLOCK_DRIFT_HOLD_BLOCKS: usize = 5 * 60 * 250;

/// Provides linear echo cancellation using dual adaptive filters.
#[derive(Debug)]
pub(crate) struct Subtractor {
    fft: Aec3Fft,
    backend: sonora_simd::SimdBackend,
    config: EchoCanceller3Config,
    num_capture_channels: usize,
    use_coarse_filter_reset_hangover: bool,
    refined_filters: Vec<AdaptiveFirFilter>,
    coarse_filters: Vec<AdaptiveFirFilter>,
    refined_gains: Vec<RefinedFilterUpdateGain>,
    coarse_gains: Vec<CoarseFilterUpdateGain>,
    filter_misadjustment_estimators: Vec<FilterMisadjustmentEstimator>,
    poor_coarse_filter_counters: Vec<usize>,
    coarse_filter_reset_hangover: Vec<i32>,
    refined_frequency_responses: Vec<Vec<[f32; FFT_LENGTH_BY_2_PLUS_1]>>,
    refined_impulse_responses: Vec<Vec<f32>>,
    kept: Vec<Kept>,
    /// Pyr's addition: blocks left of taking the clocks to run apart, and whether the
    /// filters are at their first, shorter lengths (after a start or a new delay).
    clock_drift_hold: usize,
    in_initial_state: bool,
}

impl Subtractor {
    pub(crate) fn new(
        backend: sonora_simd::SimdBackend,
        config: &EchoCanceller3Config,
        num_render_channels: usize,
        num_capture_channels: usize,
    ) -> Self {
        let max_refined_len = config
            .filter
            .refined_initial
            .length_blocks
            .max(config.filter.refined.length_blocks);
        let mut refined_filters = Vec::with_capacity(num_capture_channels);
        let mut coarse_filters = Vec::with_capacity(num_capture_channels);
        let mut refined_gains = Vec::with_capacity(num_capture_channels);
        let mut coarse_gains = Vec::with_capacity(num_capture_channels);
        let mut filter_misadjustment_estimators = Vec::with_capacity(num_capture_channels);

        let refined_frequency_responses =
            vec![vec![[0.0f32; FFT_LENGTH_BY_2_PLUS_1]; max_refined_len]; num_capture_channels];
        let refined_impulse_responses =
            vec![vec![0.0f32; get_time_domain_length(max_refined_len)]; num_capture_channels];

        for _ in 0..num_capture_channels {
            refined_filters.push(AdaptiveFirFilter::new(
                backend,
                config.filter.refined.length_blocks,
                config.filter.refined_initial.length_blocks,
                config.filter.config_change_duration_blocks,
                num_render_channels,
            ));

            coarse_filters.push(AdaptiveFirFilter::new(
                backend,
                config.filter.coarse.length_blocks,
                config.filter.coarse_initial.length_blocks,
                config.filter.config_change_duration_blocks,
                num_render_channels,
            ));

            refined_gains.push(RefinedFilterUpdateGain::new(
                &config.filter.refined_initial,
                config.filter.config_change_duration_blocks,
            ));

            coarse_gains.push(CoarseFilterUpdateGain::new(
                &config.filter.coarse_initial,
                config.filter.config_change_duration_blocks,
            ));

            filter_misadjustment_estimators.push(FilterMisadjustmentEstimator::new());
        }

        Self {
            fft: Aec3Fft::new(),
            backend,
            config: config.clone(),
            num_capture_channels,
            use_coarse_filter_reset_hangover: true,
            refined_filters,
            coarse_filters,
            refined_gains,
            coarse_gains,
            filter_misadjustment_estimators,
            poor_coarse_filter_counters: vec![0; num_capture_channels],
            coarse_filter_reset_hangover: vec![0; num_capture_channels],
            refined_frequency_responses,
            refined_impulse_responses,
            kept: vec![Kept::default(); num_capture_channels],
            clock_drift_hold: 0,
            in_initial_state: true,
        }
    }

    /// Pyr's addition: each block, whether AEC3 finds the microphone's and the speakers'
    /// clocks running apart. While it does, and for five minutes after, the filters are
    /// `Filter::clock_drift_length_blocks` long at most and compared as WebRTC compares them.
    pub(crate) fn set_clock_drift(&mut self, clock_drift: bool) {
        if self.config.filter.clock_drift_length_blocks == 0 {
            return;
        }
        let was = self.clock_drift_hold > 0;
        self.clock_drift_hold = if clock_drift {
            CLOCK_DRIFT_HOLD_BLOCKS
        } else {
            self.clock_drift_hold.saturating_sub(1)
        };
        if (self.clock_drift_hold > 0) != was && !self.in_initial_state {
            let (refined, coarse) = self.lengths();
            for ch in 0..self.num_capture_channels {
                self.refined_filters[ch].set_size_partitions(refined, false);
                self.coarse_filters[ch].set_size_partitions(coarse, false);
            }
        }
    }

    /// The two filters' lengths once the first moments are over: the settings', or while
    /// the clocks are taken to run apart, `Filter::clock_drift_length_blocks` at most.
    fn lengths(&self) -> (usize, usize) {
        let f = &self.config.filter;
        if self.clock_drift_hold > 0 {
            (
                f.refined.length_blocks.min(f.clock_drift_length_blocks),
                f.coarse.length_blocks.min(f.clock_drift_length_blocks),
            )
        } else {
            (f.refined.length_blocks, f.coarse.length_blocks)
        }
    }

    /// Performs the echo subtraction.
    pub(crate) fn process(
        &mut self,
        render_buffer: &RenderBuffer<'_>,
        capture: &Block,
        render_signal_analyzer: &RenderSignalAnalyzer,
        aec_state: &AecState,
        outputs: &mut [SubtractorOutput],
    ) {
        debug_assert_eq!(self.num_capture_channels, capture.num_channels());

        // Compute the render powers.
        let same_filter_sizes =
            self.refined_filters[0].size_partitions() == self.coarse_filters[0].size_partitions();
        let mut x2_refined = [0.0f32; FFT_LENGTH_BY_2_PLUS_1];
        let mut x2_coarse_data = [0.0f32; FFT_LENGTH_BY_2_PLUS_1];

        if same_filter_sizes {
            render_buffer.spectral_sum(self.refined_filters[0].size_partitions(), &mut x2_refined);
        } else if self.refined_filters[0].size_partitions()
            > self.coarse_filters[0].size_partitions()
        {
            render_buffer.spectral_sums(
                self.coarse_filters[0].size_partitions(),
                self.refined_filters[0].size_partitions(),
                &mut x2_coarse_data,
                &mut x2_refined,
            );
        } else {
            render_buffer.spectral_sums(
                self.refined_filters[0].size_partitions(),
                self.coarse_filters[0].size_partitions(),
                &mut x2_refined,
                &mut x2_coarse_data,
            );
        }

        let x2_coarse = if same_filter_sizes {
            &x2_refined
        } else {
            &x2_coarse_data
        };

        // Process all capture channels.
        for (ch, output) in outputs
            .iter_mut()
            .enumerate()
            .take(self.num_capture_channels)
        {
            let y = capture.view(0, ch);

            let mut s = FftData::default();
            let mut e_coarse_fft = FftData::default();

            // Form the outputs of the refined and coarse filters.
            self.refined_filters[ch].filter(render_buffer, &mut s);
            prediction_error(
                &self.fft,
                &s,
                y,
                &mut output.e_refined,
                Some(&mut output.s_refined),
            );

            self.coarse_filters[ch].filter(render_buffer, &mut s);
            prediction_error(
                &self.fft,
                &s,
                y,
                &mut output.e_coarse,
                Some(&mut output.s_coarse),
            );

            // Compute the signal powers in the subtractor output.
            output.compute_metrics(y);

            // Pyr's addition (unless it's set: the block's own figures, WebRTC's margins).
            output.compared = compare(
                &self.config.filter.comparison,
                self.clock_drift_hold > 0,
                &mut self.kept[ch],
                output,
            );

            // Adjust the filter if needed.
            let mut refined_filters_adjusted = false;
            self.filter_misadjustment_estimators[ch].update(output);
            if self.filter_misadjustment_estimators[ch].is_adjustment_needed() {
                let scale = self.filter_misadjustment_estimators[ch].get_misadjustment();
                self.refined_filters[ch].scale_filter(scale);
                for h_k in &mut self.refined_impulse_responses[ch] {
                    *h_k *= scale;
                }
                scale_filter_output(y, scale, &mut output.e_refined, &mut output.s_refined);
                self.filter_misadjustment_estimators[ch].reset();
                refined_filters_adjusted = true;
            }

            // Compute the FFTs of the refined and coarse filter outputs.
            self.fft.zero_padded_fft(
                &output.e_refined,
                Window::Hanning,
                &mut output.e_refined_fft,
            );
            self.fft
                .zero_padded_fft(&output.e_coarse, Window::Hanning, &mut e_coarse_fft);

            // Compute spectra for future use.
            e_coarse_fft.spectrum(&mut output.e2_coarse);
            output.e_refined_fft.spectrum(&mut output.e2_refined);

            // Update the refined filter.
            let mut g = FftData::default();
            if !refined_filters_adjusted {
                let disallow_leakage_diverged = self.coarse_filter_reset_hangover[ch] > 0
                    && self.use_coarse_filter_reset_hangover;

                let mut erl = [0.0f32; FFT_LENGTH_BY_2_PLUS_1];
                compute_erl(
                    self.backend,
                    &self.refined_frequency_responses[ch],
                    &mut erl,
                );
                self.refined_gains[ch].compute(
                    &FilterUpdateContext {
                        render_power: &x2_refined,
                        render_signal_analyzer,
                        subtractor_output: output,
                        erl: &erl,
                        size_partitions: self.refined_filters[ch].size_partitions(),
                        saturated_capture_signal: aec_state.saturated_capture(),
                        disallow_leakage_diverged,
                    },
                    &mut g,
                );
            } else {
                g.re.fill(0.0);
                g.im.fill(0.0);
            }
            self.refined_filters[ch].adapt_with_impulse_response(
                render_buffer,
                &g,
                &mut self.refined_impulse_responses[ch],
            );
            self.refined_filters[ch]
                .compute_frequency_response(&mut self.refined_frequency_responses[ch]);

            // Update the coarse filter.
            self.poor_coarse_filter_counters[ch] = if output.e2_refined_sum < output.e2_coarse_sum {
                self.poor_coarse_filter_counters[ch] + 1
            } else {
                0
            };

            if self.poor_coarse_filter_counters[ch] < 5 {
                self.coarse_gains[ch].compute(
                    x2_coarse,
                    render_signal_analyzer,
                    &e_coarse_fft,
                    self.coarse_filters[ch].size_partitions(),
                    aec_state.saturated_capture(),
                    &mut g,
                );
                self.coarse_filter_reset_hangover[ch] =
                    (self.coarse_filter_reset_hangover[ch] - 1).max(0);
            } else {
                self.poor_coarse_filter_counters[ch] = 0;
                self.coarse_filters[ch].set_filter(
                    self.refined_filters[ch].size_partitions(),
                    self.refined_filters[ch].get_filter(),
                );
                self.coarse_gains[ch].compute(
                    x2_coarse,
                    render_signal_analyzer,
                    &output.e_refined_fft,
                    self.coarse_filters[ch].size_partitions(),
                    aec_state.saturated_capture(),
                    &mut g,
                );
                self.coarse_filter_reset_hangover[ch] =
                    self.config.filter.coarse_reset_hangover_blocks;
            }

            self.coarse_filters[ch].adapt(render_buffer, &g);

            // Clamp the refined error output.
            for v in &mut output.e_refined {
                *v = v.clamp(-32768.0, 32767.0);
            }
        }
    }

    /// Handles echo path changes.
    pub(crate) fn handle_echo_path_change(&mut self, echo_path_variability: &EchoPathVariability) {
        if echo_path_variability.delay_change != DelayAdjustment::None {
            self.in_initial_state = true;
            for ch in 0..self.num_capture_channels {
                self.refined_filters[ch].handle_echo_path_change();
                self.coarse_filters[ch].handle_echo_path_change();
                self.refined_gains[ch].handle_echo_path_change(echo_path_variability);
                self.coarse_gains[ch].handle_echo_path_change();
                self.refined_gains[ch].set_config(&self.config.filter.refined_initial, true);
                self.coarse_gains[ch].set_config(&self.config.filter.coarse_initial, true);
                self.refined_filters[ch]
                    .set_size_partitions(self.config.filter.refined_initial.length_blocks, true);
                self.coarse_filters[ch]
                    .set_size_partitions(self.config.filter.coarse_initial.length_blocks, true);
            }
        }

        if echo_path_variability.gain_change {
            for ch in 0..self.num_capture_channels {
                self.refined_gains[ch].handle_echo_path_change(echo_path_variability);
            }
        }
    }

    /// Exits the initial state.
    pub(crate) fn exit_initial_state(&mut self) {
        self.in_initial_state = false;
        // (Pyr's addition: shorter while the clocks are taken to run apart; the settings'
        // own lengths unless that's set.)
        let (refined, coarse) = self.lengths();
        for ch in 0..self.num_capture_channels {
            self.refined_gains[ch].set_config(&self.config.filter.refined, false);
            self.coarse_gains[ch].set_config(&self.config.filter.coarse, false);
            self.refined_filters[ch].set_size_partitions(refined, false);
            self.coarse_filters[ch].set_size_partitions(coarse, false);
        }
    }

    /// Returns the block-wise frequency responses for the refined adaptive
    /// filters.
    pub(crate) fn filter_frequency_responses(&self) -> &[Vec<[f32; FFT_LENGTH_BY_2_PLUS_1]>] {
        &self.refined_frequency_responses
    }

    /// Returns the estimates of the impulse responses for the refined adaptive
    /// filters.
    pub(crate) fn filter_impulse_responses(&self) -> &[Vec<f32>] {
        &self.refined_impulse_responses
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block_buffer::BlockBuffer;
    use crate::fft_buffer::FftBuffer;
    use crate::spectrum_buffer::SpectrumBuffer;

    fn powers(y2: f32, e2_refined: f32, e2_coarse: f32, s2: f32) -> SubtractorOutput {
        SubtractorOutput {
            y2,
            e2_refined_sum: e2_refined,
            e2_coarse_sum: e2_coarse,
            s2_refined: s2,
            s2_coarse: 0.5 * s2,
            ..Default::default()
        }
    }

    /// Pyr's addition, unset: each block's own figures and WebRTC's margins, whatever came
    /// before.
    #[test]
    fn unset_the_filters_are_compared_a_block_at_a_time() {
        let cmp = FilterComparison::default();
        let mut kept = Kept::default();
        compare(&cmp, false, &mut kept, &powers(9e9, 8e9, 7e9, 1e3));
        let c = compare(&cmp, false, &mut kept, &powers(4e6, 3e6, 2e6, 1e3));
        assert_eq!((c.y2, c.e2_refined, c.e2_coarse), (4e6, 3e6, 2e6));
        assert_eq!(
            (c.smoothing, c.diverged_margin, c.coarse_output_margin, c.refined_off_margin),
            (0.0, 1.0, 0.9, 1.0)
        );
    }

    /// Pyr's addition: while the clocks are taken to run apart the filters are the shorter
    /// length and compared as WebRTC compares them, for five minutes after AEC3 last found
    /// them to; unset, the clocks change nothing.
    #[test]
    fn clocks_apart_the_filters_are_webrtcs_own() {
        let mut config = EchoCanceller3Config::default();
        config.filter.refined.length_blocks = 25;
        config.filter.coarse.length_blocks = 25;
        let mut plain = Subtractor::new(sonora_simd::SimdBackend::Scalar, &config, 1, 1);
        plain.exit_initial_state();
        plain.set_clock_drift(true);
        assert_eq!((plain.lengths(), plain.clock_drift_hold), ((25, 25), 0));

        config.filter.clock_drift_length_blocks = 13;
        config.filter.comparison = FilterComparison {
            smoothing: 0.9,
            nearend_ratio: 2.0,
            diverged_margin: 2.0,
            coarse_output_margin: 0.5,
            refined_off_margin: 0.8,
        };
        let mut s = Subtractor::new(sonora_simd::SimdBackend::Scalar, &config, 1, 1);
        s.exit_initial_state();
        assert_eq!(s.lengths(), (25, 25));
        s.set_clock_drift(true);
        assert_eq!(s.lengths(), (13, 13));
        // (Compared as WebRTC compares, the near end active or not.)
        let c = compare(&config.filter.comparison, s.clock_drift_hold > 0, &mut Kept::default(), &powers(3.6e6, 3e6, 2e6, 1e3));
        assert_eq!((c.y2, c.e2_refined, c.e2_coarse), (3.6e6, 3e6, 2e6));
        assert_eq!((c.smoothing, c.diverged_margin, c.coarse_output_margin, c.refined_off_margin), (0.0, 1.0, 0.9, 1.0));
        // Not found any more: held for five minutes, then the settings' own again.
        for _ in 0..CLOCK_DRIFT_HOLD_BLOCKS - 1 {
            s.set_clock_drift(false);
        }
        assert_eq!(s.lengths(), (13, 13));
        s.set_clock_drift(false);
        assert_eq!(s.lengths(), (25, 25));
    }

    /// Set: over the last blocks, and its margins only while the microphone holds a good deal
    /// more than the filters' echo estimate.
    #[test]
    fn set_the_margins_apply_while_the_near_end_is_active() {
        let cmp = FilterComparison {
            smoothing: 0.9,
            nearend_ratio: 2.0,
            diverged_margin: 2.0,
            coarse_output_margin: 0.5,
            refined_off_margin: 0.8,
        };
        // Only echo at the microphone, the filters' estimate about as strong: WebRTC's margins.
        let mut kept = Kept::default();
        let mut c = Compared::default();
        for _ in 0..100 {
            c = compare(&cmp, false, &mut kept, &powers(1.2e6, 3e5, 3e5, 1e6));
        }
        assert_eq!(
            (c.diverged_margin, c.coarse_output_margin, c.refined_off_margin),
            (1.0, 0.9, 1.0)
        );
        assert!((c.y2 - 1.2e6).abs() < 1e3 && (c.e2_refined - 3e5).abs() < 1e3);
        // Someone talks at the microphone, three times as strong: one block isn't enough...
        let c = compare(&cmp, false, &mut kept, &powers(3.6e6, 3e6, 3e6, 1e6));
        assert_eq!(c.diverged_margin, 1.0);
        assert!((c.y2 - (0.9 * 1.2e6 + 0.1 * 3.6e6)).abs() < 1e3, "{}", c.y2);
        // ...a few are.
        let mut c = c;
        for _ in 0..10 {
            c = compare(&cmp, false, &mut kept, &powers(3.6e6, 3e6, 3e6, 1e6));
        }
        assert_eq!(
            (c.diverged_margin, c.coarse_output_margin, c.refined_off_margin),
            (2.0, 0.5, 0.8)
        );
    }

    /// Helper to create a minimal RenderBuffer with allocated but zeroed data.
    fn make_render_buffer(
        num_partitions: usize,
        num_channels: usize,
    ) -> (BlockBuffer, SpectrumBuffer, FftBuffer) {
        let bb = BlockBuffer::new(num_partitions, 1, num_channels);
        let sb = SpectrumBuffer::new(num_partitions, num_channels);
        let fb = FftBuffer::new(num_partitions, num_channels);
        (bb, sb, fb)
    }

    #[test]
    fn subtractor_creation() {
        let config = EchoCanceller3Config::default();
        let subtractor = Subtractor::new(sonora_simd::SimdBackend::Scalar, &config, 1, 1);
        assert_eq!(subtractor.num_capture_channels, 1);
        assert_eq!(subtractor.filter_frequency_responses().len(), 1);
        assert_eq!(subtractor.filter_impulse_responses().len(), 1);
    }

    #[test]
    fn subtractor_multichannel_creation() {
        let config = EchoCanceller3Config::default();
        let subtractor = Subtractor::new(sonora_simd::SimdBackend::Scalar, &config, 2, 4);
        assert_eq!(subtractor.num_capture_channels, 4);
        assert_eq!(subtractor.filter_frequency_responses().len(), 4);
        assert_eq!(subtractor.filter_impulse_responses().len(), 4);
    }

    #[test]
    fn handle_echo_path_change_delay() {
        let config = EchoCanceller3Config::default();
        let mut subtractor = Subtractor::new(sonora_simd::SimdBackend::Scalar, &config, 1, 1);
        let variability = EchoPathVariability::new(true, DelayAdjustment::NewDetectedDelay, false);
        // Should not panic.
        subtractor.handle_echo_path_change(&variability);
    }

    #[test]
    fn handle_echo_path_change_gain() {
        let config = EchoCanceller3Config::default();
        let mut subtractor = Subtractor::new(sonora_simd::SimdBackend::Scalar, &config, 1, 1);
        let variability = EchoPathVariability::new(true, DelayAdjustment::None, false);
        // Should not panic.
        subtractor.handle_echo_path_change(&variability);
    }

    #[test]
    fn exit_initial_state_does_not_panic() {
        let config = EchoCanceller3Config::default();
        let mut subtractor = Subtractor::new(sonora_simd::SimdBackend::Scalar, &config, 1, 1);
        subtractor.exit_initial_state();
    }

    #[test]
    fn process_single_block() {
        let config = EchoCanceller3Config::default();
        let num_partitions = config
            .filter
            .refined
            .length_blocks
            .max(config.filter.coarse.length_blocks)
            + 1;
        let (bb, sb, fb) = make_render_buffer(num_partitions, 1);
        let render_buffer = RenderBuffer::new(&bb, &sb, &fb);
        let capture = Block::new(1, 1);
        let rsa = RenderSignalAnalyzer::default();
        let aec_state = AecState::new(&config, 1);
        let mut outputs = vec![SubtractorOutput::default()];

        let mut subtractor = Subtractor::new(sonora_simd::SimdBackend::Scalar, &config, 1, 1);
        subtractor.process(&render_buffer, &capture, &rsa, &aec_state, &mut outputs);

        // With zero input, all outputs should be zero/near-zero.
        assert!(outputs[0].e_refined.iter().all(|&v| v.abs() < 1e-10));
        assert!(outputs[0].e_coarse.iter().all(|&v| v.abs() < 1e-10));
    }

    #[test]
    fn filter_misadjustment_estimator_basic() {
        let mut estimator = FilterMisadjustmentEstimator::new();
        assert!(!estimator.is_adjustment_needed());

        // Feed high-error, low-y outputs to trigger adjustment.
        for _ in 0..4 {
            let output = SubtractorOutput {
                e2_refined_sum: 100_000_000.0, // Very high error.
                y2: 100_000_000.0,             // High y power.
                ..Default::default()
            };
            estimator.update(&output);
        }
        // After 4 blocks, check state.
        assert!(estimator.inv_misadjustment >= 0.0);
    }
}
