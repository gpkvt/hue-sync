//! System-output capture through PipeWire's PulseAudio compatibility server.
//!
//! PipeWire exposes a PulseAudio-compatible monitor source for the default
//! output. Using parec avoids a native libpipewire build dependency while still
//! capturing the audio routed through PipeWire on current desktop Linux systems.

use anyhow::{Context, Result, bail};
use std::io::{BufReader, Read};
use std::process::{Child, ChildStdout, Command, Stdio};

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: usize = 2;

/// Captures the default output monitor as interleaved little-endian f32 PCM.
pub struct SystemAudioCapture {
    child: Child,
    output: BufReader<ChildStdout>,
}

impl SystemAudioCapture {
    /// Start capturing the current default output monitor.
    ///
    /// Requires parec from the distribution's pulseaudio-utils package and a
    /// running PipeWire PulseAudio-compatible server.
    pub fn start() -> Result<Self> {
        let mut child = Command::new("parec")
            .args([
                "--device=@DEFAULT_MONITOR@",
                "--format=float32le",
                "--rate=48000",
                "--channels=2",
                "--raw",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("could not start parec; install pulseaudio-utils and check PipeWire is running")?;

        let stdout = child.stdout.take().context("parec stdout was not piped")?;
        Ok(Self {
            child,
            output: BufReader::with_capacity(64 * 1024, stdout),
        })
    }

    /// Read one stereo block and downmix it to mono for analysis.
    pub fn read_mono_frame(&mut self, frame_size: usize) -> Result<Vec<f32>> {
        let byte_count = frame_size
            .checked_mul(CHANNELS)
            .and_then(|n| n.checked_mul(std::mem::size_of::<f32>()))
            .context("audio frame size overflow")?;
        let mut bytes = vec![0_u8; byte_count];
        self.output.read_exact(&mut bytes).context("system audio capture ended unexpectedly")?;

        let mut mono = Vec::with_capacity(frame_size);
        for frame in bytes.chunks_exact(CHANNELS * 4) {
            let left = f32::from_le_bytes(frame[0..4].try_into().expect("four-byte sample"));
            let right = f32::from_le_bytes(frame[4..8].try_into().expect("four-byte sample"));
            mono.push(((left + right) * 0.5).clamp(-1.0, 1.0));
        }
        Ok(mono)
    }

    /// Check whether the capture process is still alive.
    pub fn is_running(&mut self) -> Result<bool> {
        Ok(self.child.try_wait()?.is_none())
    }
}

impl Drop for SystemAudioCapture {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_format_is_little_endian_float() {
        let left = 0.5_f32.to_le_bytes();
        let right = (-0.25_f32).to_le_bytes();
        let mut bytes = [0_u8; 8];
        bytes[..4].copy_from_slice(&left);
        bytes[4..].copy_from_slice(&right);
        let l = f32::from_le_bytes(bytes[..4].try_into().unwrap());
        let r = f32::from_le_bytes(bytes[4..].try_into().unwrap());
        assert_eq!((l + r) * 0.5, 0.125);
    }

    #[test]
    fn rejects_frame_size_overflow() {
        let result = usize::MAX.checked_mul(CHANNELS)
            .and_then(|n| n.checked_mul(std::mem::size_of::<f32>()));
        assert!(result.is_none());
    }
}
