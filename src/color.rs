//! Convert analysed audio features into simple RGB lighting frames.

use crate::AudioFeatures;

/// Linear RGB colour for one Hue Entertainment channel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rgb {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

/// Deterministic music-reactive colour mapping, independent of Hue transport.
pub fn music_color(features: AudioFeatures, intensity: f32, brightness: f32) -> Rgb {
    if !features.is_active() || brightness <= 0.0 {
        return Rgb::default();
    }
    let intensity = intensity.clamp(0.0, 1.0);
    let brightness = brightness.clamp(0.0, 1.0);
    let scale = brightness * (0.25 + 0.75 * features.level.clamp(0.0, 1.0));
    let bass = features.bass.clamp(0.0, 1.0);
    let mid = features.mid.clamp(0.0, 1.0);
    let treble = features.treble.clamp(0.0, 1.0);
    let beat = features.beat.clamp(0.0, 1.0);

    let red = ((bass + beat * 0.35) * intensity).clamp(0.0, 1.0);
    let green = (mid * intensity).clamp(0.0, 1.0);
    let blue = (treble * intensity + (1.0 - intensity) * 0.15).clamp(0.0, 1.0);

    Rgb {
        red: (red * scale * 255.0).round() as u8,
        green: (green * scale * 255.0).round() as u8,
        blue: (blue * scale * 255.0).round() as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_black() {
        assert_eq!(music_color(AudioFeatures::default(), 1.0, 1.0), Rgb::default());
    }

    #[test]
    fn zero_brightness_is_black() {
        let features = AudioFeatures { level: 1.0, bass: 1.0, mid: 1.0, treble: 1.0, beat: 1.0 };
        assert_eq!(music_color(features, 1.0, 0.0), Rgb::default());
    }

    #[test]
    fn output_is_bounded() {
        let features = AudioFeatures { level: 1.0, bass: 1.0, mid: 1.0, treble: 1.0, beat: 1.0 };
        let color = music_color(features, 10.0, 10.0);
        assert_eq!(color.red, 255);
        assert_eq!(color.green, 255);
        assert_eq!(color.blue, 255);
    }

    #[test]
    fn silence_stays_black_at_zero_intensity() {
        assert_eq!(music_color(AudioFeatures::default(), 0.0, 1.0), Rgb::default());
    }
}
