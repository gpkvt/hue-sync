//! HueStream v2 packet encoding.

use crate::color::Rgb;
use anyhow::{Result, ensure};

const HEADER: &[u8] = b"HueStream";
const MAX_CHANNELS_PER_PACKET: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelColor {
    pub channel_id: u8,
    pub color: Rgb,
}

/// Stateful HueStream v2 encoder with an incrementing packet sequence.
pub struct HueStreamEncoder {
    area_id: [u8; 36],
    sequence: u8,
}

impl HueStreamEncoder {
    pub fn new(area_id: &str) -> Result<Self> {
        ensure!(area_id.len() == 36 && area_id.is_ascii(),
            "Entertainment area ID must be a 36-byte ASCII UUID");
        let mut id = [0_u8; 36];
        id.copy_from_slice(area_id.as_bytes());
        Ok(Self { area_id: id, sequence: 0 })
    }

    /// Encode one RGB packet. HueStream v2 carries each 8-bit component as a
    /// duplicated-byte 16-bit big-endian value.
    pub fn encode(&mut self, colors: &[ChannelColor]) -> Result<Vec<u8>> {
        ensure!(!colors.is_empty(), "at least one channel colour is required");
        ensure!(colors.len() <= MAX_CHANNELS_PER_PACKET,
            "HueStream v2 supports at most 20 channels per packet");

        let mut packet = Vec::with_capacity(52 + colors.len() * 7);
        packet.extend_from_slice(HEADER);
        packet.extend_from_slice(&[0x02, 0x00, self.sequence, 0x00, 0x00, 0x00, 0x00]);
        packet.extend_from_slice(&self.area_id);

        for entry in colors {
            packet.push(entry.channel_id);
            for component in [entry.color.red, entry.color.green, entry.color.blue] {
                packet.push(component);
                packet.push(component);
            }
        }

        self.sequence = self.sequence.wrapping_add(1);
        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA_ID: &str = "6eaf3b98-418d-48f3-89e4-a374cf9ef290";

    #[test]
    fn encodes_huestream_v2_header_and_channel_data() {
        let mut encoder = HueStreamEncoder::new(AREA_ID).unwrap();
        let packet = encoder.encode(&[ChannelColor {
            channel_id: 3,
            color: Rgb { red: 0x12, green: 0x34, blue: 0xab },
        }]).unwrap();

        assert_eq!(&packet[..9], b"HueStream");
        assert_eq!(&packet[9..16], &[2, 0, 0, 0, 0, 0, 0]);
        assert_eq!(&packet[16..52], AREA_ID.as_bytes());
        assert_eq!(&packet[52..], &[3, 0x12, 0x12, 0x34, 0x34, 0xab, 0xab]);
    }

    #[test]
    fn increments_sequence_number() {
        let mut encoder = HueStreamEncoder::new(AREA_ID).unwrap();
        let color = [ChannelColor { channel_id: 0, color: Rgb::default() }];
        let first = encoder.encode(&color).unwrap();
        let second = encoder.encode(&color).unwrap();
        assert_eq!(first[11], 0);
        assert_eq!(second[11], 1);
    }

    #[test]
    fn rejects_invalid_area_id() {
        assert!(HueStreamEncoder::new("not-a-uuid").is_err());
    }

    #[test]
    fn rejects_empty_or_oversized_packets() {
        let mut encoder = HueStreamEncoder::new(AREA_ID).unwrap();
        assert!(encoder.encode(&[]).is_err());
        let colors = vec![ChannelColor { channel_id: 0, color: Rgb::default() }; 21];
        assert!(encoder.encode(&colors).is_err());
    }
}
