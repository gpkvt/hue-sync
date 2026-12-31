//! Windowed FFT analysis for music-reactive lighting.

use rustfft::{Fft, FftPlanner, num_complex::Complex};
use std::sync::Arc;

/// Configuration for the real-time audio analyser.
#[derive(Debug, Clone)]
pub struct AnalyzerConfig {
    pub frame_size: usize,
    pub sample_rate: u32,
    pub smoothing: f32,
    pub bass_max_hz: f32,
    pub mid_max_hz: f32,
}

impl Default for AnalyzerConfig {
    fn default() -> Self {
        Self {
            frame_size: 2048,
            sample_rate: 48_000,
            smoothing: 0.35,
            bass_max_hz: 250.0,
            mid_max_hz: 4_000.0,
        }
    }
}

/// Normalised features extracted from one audio frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AudioFeatures {
    pub level: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub beat: f32,
}

impl AudioFeatures {
    pub fn is_active(self) -> bool {
        self.level > 0.005
    }
}

/// Stateful FFT analyser. Feed consecutive mono PCM frames of frame_size.
pub struct AudioAnalyzer {
    config: AnalyzerConfig,
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    previous_bass: f32,
    smoothed: AudioFeatures,
}

impl AudioAnalyzer {
    pub fn new(config: AnalyzerConfig) -> anyhow::Result<Self> {
        anyhow::ensure!(config.frame_size >= 64 && config.frame_size.is_power_of_two(),
            "frame_size must be a power of two and at least 64");
        anyhow::ensure!(config.sample_rate > 0, "sample_rate must be non-zero");
        anyhow::ensure!((0.0..=1.0).contains(&config.smoothing) && config.smoothing > 0.0,
            "smoothing must be in (0, 1]");
        anyhow::ensure!(config.bass_max_hz > 0.0 && config.mid_max_hz > config.bass_max_hz,
            "frequency band limits are invalid");
        anyhow::ensure!(config.mid_max_hz < config.sample_rate as f32 / 2.0,
            "mid_max_hz must be below the Nyquist frequency");

        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(config.frame_size);
        let window = (0..config.frame_size)
            .map(|i| {
                let phase = std::f32::consts::TAU * i as f32
                    / (config.frame_size - 1) as f32;
                0.5 - 0.5 * phase.cos()
            })
            .collect();

        Ok(Self {
            config,
            fft,
            window,
            previous_bass: 0.0,
            smoothed: AudioFeatures::default(),
        })
    }

    /// Analyse one frame of mono floating-point PCM samples.
    pub fn process(&mut self, samples: &[f32]) -> anyhow::Result<AudioFeatures> {
        anyhow::ensure!(samples.len() == self.config.frame_size,
            "expected {} samples, received {}", self.config.frame_size, samples.len());

        let mut spectrum: Vec<Complex<f32>> = samples.iter().zip(&self.window)
            .map(|(&sample, &window)| Complex::new(sample.clamp(-1.0, 1.0) * window, 0.0))
            .collect();

        let rms = (samples.iter().map(|s| s * s).sum::<f32>()
            / samples.len() as f32).sqrt();

        self.fft.process(&mut spectrum);

        let bin_hz = self.config.sample_rate as f32 / self.config.frame_size as f32;
        let mut bass = 0.0_f32;
        let mut mid = 0.0_f32;
        let mut treble = 0.0_f32;
        let mut bass_bins = 0_u32;
        let mut mid_bins = 0_u32;
        let mut treble_bins = 0_u32;

        for (index, value) in spectrum.iter().take(self.config.frame_size / 2).enumerate().skip(1) {
            let frequency = index as f32 * bin_hz;
            let magnitude = value.norm() / self.config.frame_size as f32 * 2.0;
            if frequency < self.config.bass_max_hz {
                bass += magnitude;
                bass_bins += 1;
            } else if frequency < self.config.mid_max_hz {
                mid += magnitude;
                mid_bins += 1;
            } else {
                treble += magnitude;
                treble_bins += 1;
            }
        }

        let normalise = |sum: f32, count: u32| {
            if count == 0 { 0.0 } else { (sum / count as f32 * 8.0).clamp(0.0, 1.0) }
        };
        let raw_bass = normalise(bass, bass_bins);
        let raw = AudioFeatures {
            level: rms.clamp(0.0, 1.0),
            bass: raw_bass,
            mid: normalise(mid, mid_bins),
            treble: normalise(treble, treble_bins),
            beat: ((raw_bass - self.previous_bass).max(0.0) * 5.0).clamp(0.0, 1.0),
        };
        self.previous_bass = raw_bass;

        let alpha = self.config.smoothing;
        let blend = |old: f32, new: f32| old + alpha * (new - old);
        self.smoothed = AudioFeatures {
            level: blend(self.smoothed.level, raw.level),
            bass: blend(self.smoothed.bass, raw.bass),
            mid: blend(self.smoothed.mid, raw.mid),
            treble: blend(self.smoothed.treble, raw.treble),
            beat: raw.beat,
        };
        Ok(self.smoothed)
    }

    pub fn reset(&mut self) {
        self.previous_bass = 0.0;
        self.smoothed = AudioFeatures::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    fn tone(frequency: f32, amplitude: f32, size: usize, rate: u32) -> Vec<f32> {
        (0..size).map(|i| {
            amplitude * (std::f32::consts::TAU * frequency * i as f32 / rate as f32).sin()
        }).collect()
    }

    #[test]
    fn rejects_invalid_frame_sizes() {
        let config = AnalyzerConfig { frame_size: 1000, ..Default::default() };
        assert!(AudioAnalyzer::new(config).is_err());
    }

    #[test]
    fn silence_produces_zero_features() {
        let mut analyser = AudioAnalyzer::new(AnalyzerConfig::default()).unwrap();
        let result = analyser.process(&vec![0.0; 2048]).unwrap();
        assert_abs_diff_eq!(result.level, 0.0, epsilon = 1e-6);
        assert_abs_diff_eq!(result.bass, 0.0, epsilon = 1e-6);
        assert!(!result.is_active());
    }

    #[test]
    fn bass_tone_is_detected_in_bass_band() {
        let mut analyser = AudioAnalyzer::new(AnalyzerConfig::default()).unwrap();
        let result = analyser.process(&tone(100.0, 0.8, 2048, 48_000)).unwrap();
        assert!(result.bass > result.mid);
        assert!(result.bass > result.treble);
        assert!(result.is_active());
    }

    #[test]
    fn treble_tone_is_detected_in_treble_band() {
        let mut analyser = AudioAnalyzer::new(AnalyzerConfig::default()).unwrap();
        let result = analyser.process(&tone(8_000.0, 0.8, 2048, 48_000)).unwrap();
        assert!(result.treble > result.bass);
        assert!(result.treble > result.mid);
    }

    #[test]
    fn reset_clears_smoothed_state() {
        let mut analyser = AudioAnalyzer::new(AnalyzerConfig::default()).unwrap();
        analyser.process(&tone(100.0, 0.8, 2048, 48_000)).unwrap();
        analyser.reset();
        let result = analyser.process(&vec![0.0; 2048]).unwrap();
        assert_eq!(result, AudioFeatures::default());
    }

    #[test]
    fn rejects_wrong_input_length() {
        let mut analyser = AudioAnalyzer::new(AnalyzerConfig::default()).unwrap();
        assert!(analyser.process(&[0.0; 128]).is_err());
    }
}
