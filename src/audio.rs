//! PipeWire/PulseAudio-compatible system and per-application audio capture.
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Read};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioApplication {
    pub binary: String,
    pub name: String,
}

fn pactl(args: &[&str]) -> Result<String> {
    let output = Command::new("pactl").args(args).output()
        .context("could not run pactl; install pulseaudio-utils and check PipeWire PulseAudio compatibility")?;
    if !output.status.success() {
        bail!("pactl {} failed: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn sink_inputs() -> Result<Value> {
    let output = pactl(&["--format=json", "list", "sink-inputs"])?;
    serde_json::from_str(&output).context("could not parse PulseAudio sink-input list")
}

/// List applications that currently have an audio stream.
pub fn applications() -> Result<Vec<AudioApplication>> {
    let value = sink_inputs()?;
    let mut apps = HashMap::<String, String>::new();
    if let Some(inputs) = value.as_array() {
        for input in inputs {
            let props = match input.get("properties") { Some(value) => value, None => continue };
            let binary = props.get("application.process.binary").and_then(Value::as_str).unwrap_or("").trim();
            let app_id = props.get("application.id").and_then(Value::as_str).unwrap_or("").trim();
            let app_name = props.get("application.name").and_then(Value::as_str).unwrap_or("").trim();
            let node_name = props.get("node.name").and_then(Value::as_str).unwrap_or("").trim();
            // Some native PipeWire clients (including Limusic) do not expose
            // application.process.binary. Use their stable app ID/name instead.
            let selector = if !binary.is_empty() {
                binary
            } else if !app_id.is_empty() {
                app_id
            } else if !app_name.is_empty() {
                app_name
            } else {
                node_name
            };
            let name = if !app_name.is_empty() { app_name } else if !node_name.is_empty() { node_name } else { selector };
            if !selector.is_empty() {
                apps.entry(selector.to_string()).or_insert_with(|| name.to_string());
            }
        }
    }
    let mut result: Vec<_> = apps.into_iter().map(|(binary, name)| AudioApplication { binary, name }).collect();
    result.sort_by_key(|app| app.name.to_lowercase());
    Ok(result)
}

fn matches_application(properties: &Value, selector: &str) -> bool {
    ["application.process.binary", "application.id", "application.name", "node.name"]
        .iter()
        .any(|key| properties.get(*key).and_then(Value::as_str).is_some_and(|value| value == selector))
}

fn sink_input_location(input: &Value) -> Option<(u32, u32)> {
    let number = |key| input.get(key).and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok());
    Some((number("index")?, number("sink")?))
}

/// Every stream playing into `sink`, whether or not Hue Sync moved it there.
fn inputs_on_sink(inputs: &Value, sink: u32) -> Vec<u32> {
    inputs.as_array().into_iter().flatten()
        .filter_map(sink_input_location)
        .filter(|(_, current)| *current == sink)
        .map(|(index, _)| index)
        .collect()
}

/// Whether any of `moved` is still between sinks. Paused streams may have no
/// sink at all, so they are not waited for.
fn relinking(inputs: &Value, moved: &HashSet<u32>) -> bool {
    inputs.as_array().into_iter().flatten().any(|input| {
        let corked = input.get("corked").and_then(Value::as_bool).unwrap_or(false);
        !corked && sink_input_location(input)
            .is_some_and(|(index, sink)| sink == u32::MAX && moved.contains(&index))
    })
}

struct ApplicationRouting {
    binary: String,
    sink_name: String,
    default_sink: String,
    module_id: String,
    loopback_module_id: String,
    original_sinks: HashMap<u32, u32>,
}

impl ApplicationRouting {
    fn new(binary: &str) -> Result<Self> {
        let module_id = pactl(&["load-module", "module-null-sink", "sink_name=hue_sync_capture", "sink_properties=device.description=HueSyncCapture"])?.trim().to_string();
        if module_id.is_empty() { bail!("PulseAudio did not return a virtual sink module ID"); }
        let default_sink = match pactl(&["get-default-sink"]) {
            Ok(sink) => sink.trim().to_string(),
            Err(error) => {
                let _ = pactl(&["unload-module", &module_id]);
                return Err(error);
            }
        };
        let loopback_module_id = match pactl(&[
            "load-module", "module-loopback", "source=hue_sync_capture.monitor",
            &format!("sink={default_sink}"), "latency_msec=5",
        ]) {
            Ok(id) => id.trim().to_string(),
            Err(error) => {
                let _ = pactl(&["unload-module", &module_id]);
                return Err(error.context("could not keep selected application audio audible through the default output"));
            }
        };
        let mut routing = Self {
            binary: binary.to_string(),
            sink_name: "hue_sync_capture".to_string(),
            default_sink,
            module_id,
            loopback_module_id,
            original_sinks: HashMap::new(),
        };
        routing.refresh()?;
        Ok(routing)
    }

    fn capture_sink_index(&self) -> Result<u32> {
        let sinks: Value = serde_json::from_str(&pactl(&["--format=json", "list", "sinks"])?)
            .context("could not parse PulseAudio sink list")?;
        let index = sinks.as_array()
            .and_then(|items| items.iter().find(|item| item.get("name").and_then(Value::as_str) == Some(self.sink_name.as_str())))
            .and_then(|item| item.get("index")).and_then(Value::as_u64)
            .context("Hue Sync virtual audio sink was not found")?;
        Ok(index as u32)
    }

    fn refresh(&mut self) -> Result<()> {
        let value = sink_inputs()?;
        let Some(inputs) = value.as_array() else { return Ok(()); };
        let target_index = self.capture_sink_index()?;
        let mut present = HashSet::new();
        for input in inputs {
            let Some(index) = input.get("index").and_then(Value::as_u64).map(|v| v as u32) else { continue; };
            let Some(sink) = input.get("sink").and_then(Value::as_u64).map(|v| v as u32) else { continue; };
            let props = match input.get("properties") { Some(value) => value, None => continue };
            if !matches_application(props, &self.binary) { continue; }
            present.insert(index);
            if self.original_sinks.contains_key(&index) || sink == target_index { continue; }
            pactl(&["move-sink-input", &index.to_string(), &target_index.to_string()])?;
            self.original_sinks.insert(index, sink);
        }
        self.original_sinks.retain(|index, _| present.contains(index));
        Ok(())
    }

    /// Move every stream off the capture sink and wait until it has arrived.
    /// The session manager pauses media players whose output disappears, so the
    /// sink must be empty before it is unloaded. This includes streams that
    /// Hue Sync never moved: a player opening a new stream for its next track
    /// is placed on the capture sink directly by the session manager.
    fn restore_streams(&self) -> Result<()> {
        const TIMEOUT: Duration = Duration::from_secs(2);
        const POLL_INTERVAL: Duration = Duration::from_millis(20);

        let capture_sink = self.capture_sink_index()?;
        // The default output may have changed since syncing started.
        let fallback = pactl(&["get-default-sink"]).ok()
            .map(|sink| sink.trim().to_string())
            .filter(|sink| !sink.is_empty() && *sink != self.sink_name)
            .unwrap_or_else(|| self.default_sink.clone());
        let deadline = Instant::now() + TIMEOUT;
        let mut moved = HashSet::new();
        loop {
            let inputs = sink_inputs()?;
            let remaining = inputs_on_sink(&inputs, capture_sink);
            if remaining.is_empty() && !relinking(&inputs, &moved) { return Ok(()); }
            if Instant::now() >= deadline {
                bail!("timed out moving application audio back to its original output");
            }
            for index in remaining {
                if !moved.insert(index) { continue; }
                let input = index.to_string();
                let restored = self.original_sinks.get(&index)
                    .is_some_and(|sink| pactl(&["move-sink-input", &input, &sink.to_string()]).is_ok());
                if !restored {
                    // The stream may also have ended meanwhile; the next poll decides.
                    let _ = pactl(&["move-sink-input", &input, &fallback]);
                }
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }
}

impl Drop for ApplicationRouting {
    fn drop(&mut self) {
        if let Err(error) = self.restore_streams() {
            tracing::warn!("Could not restore application audio routing: {error:#}");
        }
        let _ = pactl(&["unload-module", &self.loopback_module_id]);
        let _ = pactl(&["unload-module", &self.module_id]);
    }
}

/// Captures selected audio as interleaved little-endian f32 PCM.
pub struct SystemAudioCapture {
    child: Child,
    output: BufReader<ChildStdout>,
    routing: Option<ApplicationRouting>,
}

impl SystemAudioCapture {
    pub fn start() -> Result<Self> { Self::start_for_source("system") }

    /// "system" captures the default output monitor. "app:<binary>" isolates
    /// that application's streams through a temporary null sink and restores
    /// their original sink routing when capture ends.
    pub fn start_for_source(source: &str) -> Result<Self> {
        let routing = if let Some(binary) = source.strip_prefix("app:") {
            anyhow::ensure!(!binary.trim().is_empty(), "selected audio application is empty");
            Some(ApplicationRouting::new(binary)?)
        } else {
            anyhow::ensure!(source == "system", "unknown audio source: {source}");
            None
        };
        let device = routing.as_ref().map(|_| "hue_sync_capture.monitor").unwrap_or("@DEFAULT_MONITOR@");
        let mut child = Command::new("parec")
            .args(["--device", device, "--format=float32le", "--rate=48000", "--channels=2", "--latency-msec=5", "--raw"])
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())
            .spawn().context("could not start parec; install pulseaudio-utils and check PipeWire is running")?;
        let stdout = child.stdout.take().context("parec stdout was not piped")?;
        Ok(Self { child, output: BufReader::with_capacity(4 * 1024, stdout), routing })
    }

    pub fn refresh_application_routing(&mut self) -> Result<()> {
        if let Some(routing) = self.routing.as_mut() { routing.refresh()?; }
        Ok(())
    }

    pub fn read_mono_frame(&mut self, frame_size: usize) -> Result<Vec<f32>> {
        let byte_count = frame_size.checked_mul(CHANNELS)
            .and_then(|n| n.checked_mul(std::mem::size_of::<f32>()))
            .context("audio frame size overflow")?;
        let mut bytes = vec![0_u8; byte_count];
        self.output.read_exact(&mut bytes).context("audio capture ended unexpectedly")?;
        let mut mono = Vec::with_capacity(frame_size);
        for frame in bytes.chunks_exact(CHANNELS * 4) {
            let left = f32::from_le_bytes(frame[0..4].try_into().expect("four-byte sample"));
            let right = f32::from_le_bytes(frame[4..8].try_into().expect("four-byte sample"));
            mono.push(((left + right) * 0.5).clamp(-1.0, 1.0));
        }
        Ok(mono)
    }

    pub fn is_running(&mut self) -> Result<bool> { Ok(self.child.try_wait()?.is_none()) }
}

impl Drop for SystemAudioCapture {
    fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); }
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
    fn recognizes_native_pipewire_application_without_process_binary() {
        let properties = serde_json::json!({
            "application.name": "Limusic",
            "application.id": "Limusic",
            "node.name": "Limusic"
        });
        assert!(matches_application(&properties, "Limusic"));
        assert!(!matches_application(&properties, "other-app"));
    }

    #[test]
    fn recognizes_process_binary_for_existing_app_sources() {
        let properties = serde_json::json!({
            "application.name": "Insta360 Studio",
            "application.process.binary": "wine-preloader"
        });
        assert!(matches_application(&properties, "wine-preloader"));
    }

    #[test]
    fn finds_every_stream_on_the_capture_sink() {
        let inputs = serde_json::json!([
            { "index": 10, "sink": 59, "corked": false },
            { "index": 11, "sink": 45, "corked": false },
            { "index": 12, "sink": 59, "corked": true },
        ]);
        assert_eq!(inputs_on_sink(&inputs, 59), [10, 12]);
        assert!(inputs_on_sink(&inputs, 7).is_empty());
    }

    #[test]
    fn waits_only_for_playing_streams_that_were_moved() {
        let inputs = serde_json::json!([
            { "index": 10, "sink": u32::MAX, "corked": false },
            { "index": 11, "sink": u32::MAX, "corked": true },
            { "index": 12, "sink": 45, "corked": false },
        ]);
        assert!(relinking(&inputs, &HashSet::from([10])));
        assert!(!relinking(&inputs, &HashSet::from([11, 12])));
    }

    #[test]
    fn rejects_frame_size_overflow() {
        assert!(usize::MAX.checked_mul(CHANNELS).and_then(|n| n.checked_mul(4)).is_none());
    }
}
