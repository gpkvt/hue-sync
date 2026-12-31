//! Convert analysed audio features into music-reactive RGB lighting frames.

use crate::AudioFeatures;

/// Linear RGB colour for one Hue Entertainment channel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rgb {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

/// Map the spectral balance to hue, reaction intensity to saturation, and the
/// brightness control to the output value. The audio level gently modulates
/// brightness without making ordinary music playback look almost dark.
pub fn music_color(features: AudioFeatures, intensity: f32, brightness: f32) -> Rgb {
    if !features.is_active() || brightness <= 0.0 {
        return Rgb::default();
    }

    let intensity = intensity.clamp(0.0, 1.0);
    let brightness = brightness.clamp(0.0, 1.0);
    let bass = features.bass.max(0.0);
    let mid = features.mid.max(0.0);
    let treble = features.treble.max(0.0);
    let total = bass + mid + treble;

    // Bass, midrange and treble occupy distinct parts of the colour wheel.
    // A circular weighted average avoids abrupt jumps when bands overlap.
    let (mut x, mut y) = if total > f32::EPSILON {
        let bass_weight = bass / total;
        let mid_weight = mid / total;
        let treble_weight = treble / total;
        (
            bass_weight + mid_weight * -0.5 + treble_weight * -0.5,
            mid_weight * 0.866_025_4 + treble_weight * -0.866_025_4,
        )
    } else {
        (1.0, 0.0)
    };

    // Prefer the dominant band when the three vectors nearly cancel out.
    if x.hypot(y) < 0.08 {
        if bass >= mid && bass >= treble {
            (x, y) = (1.0, 0.0);
        } else if mid >= treble {
            (x, y) = (-0.5, 0.866_025_4);
        } else {
            (x, y) = (-0.5, -0.866_025_4);
        }
    }

    let hue = (y.atan2(x).to_degrees() + 360.0).rem_euclid(360.0);
    let hue = (hue - features.beat.clamp(0.0, 1.0) * 24.0).rem_euclid(360.0);
    let saturation = intensity;
    let activity = features.level.clamp(0.0, 1.0).sqrt();
    let value = brightness * (0.25 + 0.75 * activity);

    hsv_to_rgb(hue, saturation, value)
}

fn hsv_to_rgb(hue: f32, saturation: f32, value: f32) -> Rgb {
    let chroma = value * saturation;
    let sector = hue.rem_euclid(360.0) / 60.0;
    let x = chroma * (1.0 - (sector.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = value - chroma;
    Rgb {
        red: ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        green: ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        blue: ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn features(bass: f32, mid: f32, treble: f32) -> AudioFeatures {
        AudioFeatures { level: 0.25, bass, mid, treble, beat: 0.0 }
    }

    #[test]
    fn silence_is_black() {
        assert_eq!(music_color(AudioFeatures::default(), 1.0, 1.0), Rgb::default());
    }

    #[test]
    fn zero_brightness_is_black() {
        assert_eq!(music_color(features(1.0, 0.0, 0.0), 1.0, 0.0), Rgb::default());
    }

    #[test]
    fn intensity_changes_colour_saturation() {
        let input = features(1.0, 0.0, 0.0);
        let low = music_color(input, 0.0, 1.0);
        let high = music_color(input, 1.0, 1.0);
        assert!(low.red > 0 && low.green > 0 && low.blue > 0);
        // At hue 0° red remains at full value; lower saturation mixes in
        // white, so green and blue must decrease as intensity increases.
        assert_eq!(high.red, low.red);
        assert!(low.green > high.green);
        assert!(low.blue > high.blue);
        assert_eq!(high.green, 0);
        assert_eq!(high.blue, 0);
    }

    #[test]
    fn brightness_scales_the_whole_output() {
        let input = features(1.0, 0.0, 0.0);
        let full = music_color(input, 1.0, 1.0);
        let half = music_color(input, 1.0, 0.5);
        assert!(full.red > half.red);
        assert!((full.red as i16 - 2 * half.red as i16).abs() <= 1);
    }

    #[test]
    fn spectral_bands_produce_distinct_colours() {
        let bass = music_color(features(1.0, 0.0, 0.0), 1.0, 1.0);
        let mid = music_color(features(0.0, 1.0, 0.0), 1.0, 1.0);
        let treble = music_color(features(0.0, 0.0, 1.0), 1.0, 1.0);
        assert!(bass.red > bass.green && bass.red > bass.blue);
        assert!(mid.green > mid.red && mid.green > mid.blue);
        assert!(treble.blue > treble.red && treble.blue > treble.green);
    }

    #[test]
    fn output_is_bounded() {
        let color = music_color(features(10.0, 10.0, 10.0), 10.0, 10.0);
        assert!(color.red <= 255 && color.green <= 255 && color.blue <= 255);
    }
}
