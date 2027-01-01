use anyhow::{Context, Result};
use hue_sync::{
    AnalyzerConfig, AudioAnalyzer,
    audio::SystemAudioCapture,
    bridge::{HueAvailableLamp, HueBridgeClient, HueChannel, HueEntertainmentLamp, HueScene, discover},
    color::{music_color, Rgb},
    stream::ChannelColor,
    config::{AppConfig, AreaLayout, NormalScene},
    dtls::HueDtlsStreamer,
};
use std::net::IpAddr;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("audio-test") => audio_test(),
        Some("audio-apps") => list_audio_apps(),
        Some("sync") => run_sync(),
        Some("discover") => discover_bridges(),
        Some("pair") => pair(args.next()),
        Some("areas") => list_areas(),
        Some("lamps") => list_lamps(args.next()),
        Some("devices") => list_available_lamps(),
        Some("create-area") => create_area(args.collect()),
        Some("select-area") => select_area(args.next()),
        Some("scenes") => list_scenes(),
        Some("activate-scene") => activate_scene(args.next()),
        Some("select-scene") => select_scene(args.next()),
        Some("scene") => activate_normal_scene(),
        Some("--help" | "-h") | None => {
            print_help();
            Ok(())
        }
        Some(command) => anyhow::bail!("unknown command: {command}"),
    }
}

fn print_help() {
    println!("Hue Sync for Linux");
    println!();
    println!("Usage:");
    println!("  hue-sync discover             Find Hue Bridges on the local network");
    println!("  hue-sync pair <bridge-ip>     Pair with a Bridge (press its link button first)");
    println!("  hue-sync areas                List configured Entertainment areas");
    println!("  hue-sync lamps <area-id>      List lamps and their Entertainment channel positions");
    println!("  hue-sync devices              List compatible lamps for a new Entertainment area");
    println!("  hue-sync create-area <name> <service-id>...  Create an Entertainment area");
    println!("  hue-sync select-area <id>     Select the Entertainment area to use");
    println!("  hue-sync scenes               List the scenes stored on the Bridge");
    println!("  hue-sync activate-scene <id>  Activate a scene (only while no synchronisation is active)");
    println!("  hue-sync select-scene <id>    Select the normal scene to return to after syncing");
    println!("  hue-sync scene                Switch the lights to the selected normal scene");
    println!("  hue-sync audio-test           Capture system output and show audio levels");
    println!("  hue-sync audio-apps           List currently active audio applications");
    println!("  hue-sync sync                Synchronise the selected Hue area with the configured audio source (settings are read live)");
    println!("  hue-sync --help               Show this help");
}

fn discover_bridges() -> Result<()> {
    println!("Searching the local network for Hue Bridges...");
    let bridges = discover(Duration::from_secs(3))?;
    if bridges.is_empty() {
        println!("No Hue Bridges found.");
    } else {
        for bridge in bridges {
            println!("{bridge}");
        }
    }
    Ok(())
}

fn pair(address: Option<String>) -> Result<()> {
    let address = address.context("usage: hue-sync pair <bridge-ip>")?;
    let address: IpAddr = address.parse().context("bridge address must be an IP address")?;
    println!("Press the link button on the Hue Bridge now.");
    println!("Waiting up to 30 seconds; pairing is retried automatically...");
    let credentials = HueBridgeClient::new(address)?.pair()?;

    let mut config = AppConfig::load()?;
    config.hue = Some(credentials);
    config.entertainment_area = None;
    config.normal_scene = None;
    config.save()?;
    println!("Hue Bridge paired. Credentials saved in the user configuration.");
    Ok(())
}

fn list_areas() -> Result<()> {
    let config = AppConfig::load()?;
    let credentials = config.hue.context("no paired Hue Bridge; run hue-sync pair <bridge-ip> first")?;
    let areas = HueBridgeClient::new(credentials.bridge)?
        .entertainment_areas(&credentials.app_key)?;

    if areas.is_empty() {
        println!("No Entertainment areas found. Create one in the Philips Hue app first.");
        return Ok(());
    }

    for area in areas {
        let selected = config.entertainment_area.as_deref() == Some(area.id.as_str());
        println!(
            "{}{}  [{}]  {}",
            if selected { "* " } else { "  " },
            area.name,
            area.status,
            area.id
        );
    }
    Ok(())
}

// The GUI parses these tab-separated lines; keep the field order stable.
fn available_lamp_line(lamp: &HueAvailableLamp) -> String {
    format!("{}\t{}", lamp.service_id, lamp.name)
}

fn entertainment_lamp_line(lamp: &HueEntertainmentLamp) -> String {
    format!("{}\t{}\t{:.4}\t{:.4}", lamp.channel_id, lamp.name, lamp.x, lamp.y)
}

fn scene_line(scene: &HueScene) -> String {
    format!("{}\t{}\t{}", scene.id, scene.group, scene.name)
}

fn list_available_lamps() -> Result<()> {
    let config = AppConfig::load()?;
    let credentials = config.hue.context("no paired Hue Bridge; run hue-sync pair <bridge-ip> first")?;
    let bridge = HueBridgeClient::new(credentials.bridge)?;
    for lamp in bridge.available_entertainment_lamps(&credentials.app_key)? {
        println!("{}", available_lamp_line(&lamp));
    }
    Ok(())
}

fn create_area(arguments: Vec<String>) -> Result<()> {
    anyhow::ensure!(arguments.len() >= 2, "usage: hue-sync create-area <name> <service-id>...");
    let name = &arguments[0];
    let service_ids = &arguments[1..];
    let mut config = AppConfig::load()?;
    let credentials = config.hue.clone().context("no paired Hue Bridge; run hue-sync pair <bridge-ip> first")?;
    let bridge = HueBridgeClient::new(credentials.bridge)?;
    let id = bridge.create_entertainment_area(&credentials.app_key, name, service_ids)?;
    config.entertainment_area = Some(id.clone());
    config.save()?;
    println!("{name}\t{id}");
    Ok(())
}

fn list_lamps(area_id: Option<String>) -> Result<()> {
    let area_id = area_id.context("usage: hue-sync lamps <area-id>")?;
    let config = AppConfig::load()?;
    let credentials = config.hue.context("no paired Hue Bridge; run hue-sync pair <bridge-ip> first")?;
    let bridge = HueBridgeClient::new(credentials.bridge)?;
    let areas = bridge.entertainment_areas(&credentials.app_key)?;
    let area = areas.iter().find(|area| area.id == area_id)
        .with_context(|| format!("Entertainment area not found: {area_id}"))?;
    for lamp in bridge.entertainment_lamps(&credentials.app_key, area)? {
        println!("{}", entertainment_lamp_line(&lamp));
    }
    Ok(())
}

fn select_area(area_id: Option<String>) -> Result<()> {
    let area_id = area_id.context("usage: hue-sync select-area <area-id>")?;
    let mut config = AppConfig::load()?;
    let credentials = config.hue.as_ref()
        .context("no paired Hue Bridge; run hue-sync pair <bridge-ip> first")?;
    let areas = HueBridgeClient::new(credentials.bridge)?
        .entertainment_areas(&credentials.app_key)?;

    let selected = areas.iter().find(|area| area.id == area_id)
        .with_context(|| format!("Entertainment area not found: {area_id}"))?;
    let name = selected.name.clone();
    config.entertainment_area = Some(area_id);
    config.save()?;
    println!("Selected Entertainment area: {name}");
    Ok(())
}

fn scene_label(scene: &HueScene) -> String {
    format!("{} – {}", scene.group, scene.name)
}

fn list_scenes() -> Result<()> {
    let config = AppConfig::load()?;
    let credentials = config.hue.context("no paired Hue Bridge; run hue-sync pair <bridge-ip> first")?;
    let scenes = HueBridgeClient::new(credentials.bridge)?.scenes(&credentials.app_key)?;
    if scenes.is_empty() {
        println!("No scenes found. Create one in the Philips Hue app first.");
    }
    for scene in scenes {
        println!("{}", scene_line(&scene));
    }
    Ok(())
}

fn activate_scene(scene_id: Option<String>) -> Result<()> {
    let scene_id = scene_id.context("usage: hue-sync activate-scene <scene-id>")?;
    let config = AppConfig::load()?;
    let credentials = config.hue.context("no paired Hue Bridge; run hue-sync pair <bridge-ip> first")?;
    let bridge = HueBridgeClient::new(credentials.bridge)?;
    let scenes = bridge.scenes(&credentials.app_key)?;
    let scene = scenes.iter().find(|scene| scene.id == scene_id)
        .with_context(|| format!("scene not found: {scene_id}"))?;
    bridge.activate_scene(&credentials.app_key, &scene.id)?;
    println!("Activated scene: {} ({})", scene.name, scene.group);
    Ok(())
}

fn select_scene(scene_id: Option<String>) -> Result<()> {
    let scene_id = scene_id.context("usage: hue-sync select-scene <scene-id>")?;
    let mut config = AppConfig::load()?;
    let credentials = config.hue.as_ref()
        .context("no paired Hue Bridge; run hue-sync pair <bridge-ip> first")?;
    let scenes = HueBridgeClient::new(credentials.bridge)?.scenes(&credentials.app_key)?;
    let scene = scenes.iter().find(|scene| scene.id == scene_id)
        .with_context(|| format!("Hue scene not found: {scene_id}"))?;
    let name = scene_label(scene);
    config.normal_scene = Some(NormalScene { id: scene_id, name: name.clone() });
    config.save()?;
    println!("Selected normal scene: {name}");
    Ok(())
}

fn activate_normal_scene() -> Result<()> {
    let config = AppConfig::load()?;
    let credentials = config.hue.context("no paired Hue Bridge; run hue-sync pair <bridge-ip> first")?;
    let scene = config.normal_scene
        .context("no normal scene selected; run hue-sync scenes and hue-sync select-scene <id>")?;
    HueBridgeClient::new(credentials.bridge)?.activate_scene(&credentials.app_key, &scene.id)?;
    println!("Switched to scene: {}", scene.name);
    Ok(())
}

fn list_audio_apps() -> Result<()> {
    let apps = hue_sync::audio::applications()?;
    if apps.is_empty() {
        println!("No active audio applications found. Start audio and try again.");
    }
    for app in apps {
        println!("{}\t{}", app.binary, app.name);
    }
    Ok(())
}

fn audio_test() -> Result<()> {
    const FRAME_SIZE: usize = 512;

    println!("Capturing the default system output through PipeWire...");
    println!("Press Ctrl+C to stop.");

    let mut capture = SystemAudioCapture::start()?;
    let mut analyser = AudioAnalyzer::new(AnalyzerConfig::default())?;
    let mut frames_until_report = 5_u8;

    loop {
        let samples = capture.read_mono_frame(FRAME_SIZE)?;
        let features = analyser.process(&samples)?;
        frames_until_report -= 1;

        if frames_until_report == 0 {
            frames_until_report = 5;
            println!(
                "level {:5.1}% | bass {:5.1}% | mid {:5.1}% | treble {:5.1}% | beat {:5.1}%",
                features.level * 100.0,
                features.bass * 100.0,
                features.mid * 100.0,
                features.treble * 100.0,
                features.beat * 100.0,
            );
        }
    }
}

struct EntertainmentGuard {
    bridge: HueBridgeClient,
    app_key: String,
    area_id: String,
}

impl Drop for EntertainmentGuard {
    fn drop(&mut self) {
        if let Err(error) = self.bridge.set_entertainment_stream(&self.app_key, &self.area_id, false) {
            eprintln!("Could not stop Hue Entertainment stream cleanly: {error:#}");
        }
    }
}

fn run_sync() -> Result<()> {
    const FRAME_SIZE: usize = 512;

    let config = AppConfig::load()?;
    let credentials = config.hue.as_ref()
        .context("no paired Hue Bridge; run hue-sync pair <bridge-ip> first")?;
    let area_id = config.entertainment_area.as_deref()
        .context("no Entertainment area selected; run hue-sync areas and hue-sync select-area <id>")?;

    let bridge = HueBridgeClient::new(credentials.bridge)?;
    let areas = bridge.entertainment_areas(&credentials.app_key)?;
    let area = areas.iter().find(|area| area.id == area_id)
        .context("the selected Entertainment area no longer exists on the Hue Bridge")?;
    let channels: Vec<u8> = area.channels.iter().map(|channel| channel.channel_id).collect();
    anyhow::ensure!(!channels.is_empty(), "selected Entertainment area has no stream channels");
    let mut positions = channel_positions(&area.channels, &config.area_layouts, area_id);

    // Handle Ctrl+C before touching audio routing or the Bridge, so stopping
    // while still connecting also restores both.
    let running = Arc::new(AtomicBool::new(true));
    let signal_running = Arc::clone(&running);
    ctrlc::set_handler(move || signal_running.store(false, Ordering::SeqCst))
        .context("could not install Ctrl+C handler")?;

    // Start audio capture before activating the area, so a missing audio server
    // cannot leave the Hue Bridge in streaming mode.
    let mut capture = SystemAudioCapture::start_for_source(&config.settings.audio_source)?;
    let mut analyser = AudioAnalyzer::new(AnalyzerConfig::default())?;

    bridge.set_entertainment_stream(&credentials.app_key, area_id, true)?;
    let _guard = EntertainmentGuard {
        bridge: bridge.clone(),
        app_key: credentials.app_key.clone(),
        area_id: area_id.to_owned(),
    };

    let mut streamer = HueDtlsStreamer::connect(
        credentials.bridge,
        &credentials.app_key,
        &credentials.client_key,
        area_id,
    )?;

    let mut settings = AppConfig::load()?.settings;
    settings.validate()?;
    let mut active_audio_source = settings.audio_source.clone();
    let mut last_settings_check = Instant::now();
    let mut last_audio_route_check = Instant::now();
    let mut previous_color: Option<Rgb> = None;
    let mut last_audio_color: Option<Rgb> = None;
    let mut silence_started = Some(Instant::now());
    println!("Synchronising audio with Hue area: {}", area.name);
    println!("Press Ctrl+C to stop.");

    while running.load(Ordering::SeqCst) {
        if last_settings_check.elapsed() >= Duration::from_millis(150) {
            if let Ok(config) = AppConfig::load() {
                if config.settings.validate().is_ok() {
                    if config.settings.audio_source != active_audio_source {
                        drop(capture);
                        capture = SystemAudioCapture::start_for_source(&config.settings.audio_source)?;
                        active_audio_source = config.settings.audio_source.clone();
                        last_audio_route_check = Instant::now();
                    }
                    settings = config.settings;
                    positions = channel_positions(&area.channels, &config.area_layouts, area_id);
                }
            }
            last_settings_check = Instant::now();
        }
        if last_audio_route_check.elapsed() >= Duration::from_millis(500) {
            if let Err(error) = capture.refresh_application_routing() {
                tracing::warn!("Could not refresh selected application audio routing: {error:#}");
            }
            last_audio_route_check = Instant::now();
        }
        let samples = capture.read_mono_frame(FRAME_SIZE)?;
        let features = analyser.process(&samples)?;
        // Treat very low RMS as a track gap, not as a request to switch the
        // Entertainment lights off. Keep the last music colour and breathe it.
        let audio_active = features.level > 0.008;
        let target = if audio_active {
            let color = music_color(features, settings.intensity, settings.brightness);
            last_audio_color = Some(color);
            silence_started = None;
            color
        } else {
            let started = *silence_started.get_or_insert_with(Instant::now);
            let base = last_audio_color.unwrap_or(Rgb { red: 80, green: 56, blue: 32 });
            scale_color(base, silence_brightness(started.elapsed()))
        };
        // Keep the silence transition soft regardless of the user-selected
        // music reaction speed. Normal playback continues to honour that speed.
        let blend = if audio_active { 0.65 + settings.speed * 0.35 } else { 0.08 };
        let color = previous_color.map_or(target, |previous| Rgb {
            red: (previous.red as f32 + (target.red as f32 - previous.red as f32) * blend).round() as u8,
            green: (previous.green as f32 + (target.green as f32 - previous.green as f32) * blend).round() as u8,
            blue: (previous.blue as f32 + (target.blue as f32 - previous.blue as f32) * blend).round() as u8,
        });
        previous_color = Some(color);
        let colors: Vec<ChannelColor> = channels.iter().enumerate().map(|(index, &channel_id)| {
            let fraction = hue_fraction(&settings.distribution, positions.as_deref(), index, channels.len());
            ChannelColor { channel_id, color: rotate_hue(color, settings.color_range * fraction) }
        }).collect();
        streamer.send_colors(&colors)?;
    }

    println!("Stopping Hue Entertainment stream...");
    Ok(())
}


/// Room-plan position of each channel, in channel order. Positions arranged in
/// Hue Sync take precedence over the ones set in the Hue app. Returns nothing
/// when all lamps share one spot, since that says nothing about the room.
fn channel_positions(channels: &[HueChannel], layouts: &[AreaLayout], area_id: &str) -> Option<Vec<(f32, f32)>> {
    let saved = layouts.iter().find(|layout| layout.area_id == area_id);
    let positions: Vec<(f32, f32)> = channels.iter().map(|channel| {
        saved.and_then(|layout| layout.lamps.iter().find(|lamp| lamp.channel_id == channel.channel_id))
            .map_or_else(|| channel.position.on_plan(), |lamp| (lamp.x.clamp(0.0, 1.0), lamp.y.clamp(0.0, 1.0)))
    }).collect();
    positions.windows(2).any(|pair| pair[0] != pair[1]).then_some(positions)
}

/// Share of the colour range by which a channel's hue is shifted. Without
/// usable positions, lamps are spread in channel order.
fn hue_fraction(distribution: &str, positions: Option<&[(f32, f32)]>, index: usize, count: usize) -> f32 {
    let position = positions.and_then(|positions| positions.get(index));
    match distribution {
        "alternate" => {
            let first = position.map_or(index.is_multiple_of(2), |(x, _)| *x < 0.5);
            if first { 0.0 } else { 0.5 }
        }
        "spectrum" => match position {
            Some((x, y)) => x * 0.75 + (1.0 - y) * 0.25,
            None if count > 1 => index as f32 / (count - 1) as f32,
            None => 0.0,
        },
        _ => 0.0,
    }
}

/// Brightness envelope used while the audio stream is silent. Fade from
/// the last music level, then repeatedly breathe between 20% and 50%.
fn silence_brightness(elapsed: Duration) -> f32 {
    const FADE_OUT: Duration = Duration::from_millis(800);
    const BREATH_PERIOD_SECONDS: f32 = 3.6;
    if elapsed < FADE_OUT {
        return 1.0 - 0.5 * (elapsed.as_secs_f32() / FADE_OUT.as_secs_f32());
    }
    let phase = (elapsed - FADE_OUT).as_secs_f32()
        * std::f32::consts::TAU / BREATH_PERIOD_SECONDS;
    0.35 + 0.15 * phase.cos()
}

fn scale_color(color: Rgb, factor: f32) -> Rgb {
    let factor = factor.clamp(0.0, 1.0);
    Rgb {
        red: (color.red as f32 * factor).round() as u8,
        green: (color.green as f32 * factor).round() as u8,
        blue: (color.blue as f32 * factor).round() as u8,
    }
}

fn rotate_hue(color: Rgb, degrees: f32) -> Rgb {
    if degrees == 0.0 || color == Rgb::default() {
        return color;
    }
    let r = color.red as f32 / 255.0;
    let g = color.green as f32 / 255.0;
    let b = color.blue as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let mut hue = if delta == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / delta) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    hue = (hue + degrees).rem_euclid(360.0);
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    let chroma = max * saturation;
    let x = chroma * (1.0 - (((hue / 60.0) % 2.0) - 1.0).abs());
    let (rr, gg, bb) = match (hue / 60.0) as u32 {
        0 => (chroma, x, 0.0), 1 => (x, chroma, 0.0), 2 => (0.0, chroma, x),
        3 => (0.0, x, chroma), 4 => (x, 0.0, chroma), _ => (chroma, 0.0, x),
    };
    let m = max - chroma;
    Rgb {
        red: ((rr + m) * 255.0).round() as u8,
        green: ((gg + m) * 255.0).round() as u8,
        blue: ((bb + m) * 255.0).round() as u8,
    }
}


#[cfg(test)]
mod silence_tests {
    use super::*;

    #[test]
    fn silence_fades_down_before_breathing() {
        assert!((silence_brightness(Duration::ZERO) - 1.0).abs() < f32::EPSILON);
        assert!((silence_brightness(Duration::from_millis(800)) - 0.5).abs() < 0.001);
    }

    #[test]
    fn silence_breathes_between_twenty_and_fifty_percent() {
        let low = silence_brightness(Duration::from_millis(2_600));
        let high = silence_brightness(Duration::from_millis(4_400));
        assert!((low - 0.2).abs() < 0.001);
        assert!((high - 0.5).abs() < 0.001);
    }

    #[test]
    fn scaling_never_changes_the_retained_colour() {
        let color = Rgb { red: 200, green: 100, blue: 50 };
        let dimmed = scale_color(color, 0.25);
        assert_eq!(dimmed, Rgb { red: 50, green: 25, blue: 13 });
    }
}

#[cfg(test)]
mod output_tests {
    use super::*;

    #[test]
    fn available_lamps_are_tab_separated() {
        let lamp = HueAvailableLamp { service_id: "abc-123".into(), name: "Desk lamp".into() };
        assert_eq!(available_lamp_line(&lamp).split('\t').collect::<Vec<_>>(), ["abc-123", "Desk lamp"]);
    }

    #[test]
    fn entertainment_lamps_are_tab_separated() {
        let lamp = HueEntertainmentLamp { channel_id: 3, name: "Desk lamp".into(), x: 0.25, y: 1.0 };
        assert_eq!(
            entertainment_lamp_line(&lamp).split('\t').collect::<Vec<_>>(),
            ["3", "Desk lamp", "0.2500", "1.0000"]
        );
    }

    #[test]
    fn scenes_are_tab_separated() {
        let scene = HueScene { id: "abc-123".into(), name: "Relax".into(), group: "Living room".into() };
        assert_eq!(scene_line(&scene).split('\t').collect::<Vec<_>>(), ["abc-123", "Living room", "Relax"]);
    }
}

#[cfg(test)]
mod position_tests {
    use super::*;
    use hue_sync::{bridge::HuePosition, config::LampPosition};

    fn channel(channel_id: u8, x: f32, y: f32) -> HueChannel {
        HueChannel { channel_id, position: HuePosition { x, y, z: 0.0 }, members: Vec::new() }
    }

    #[test]
    fn bridge_positions_are_used_until_lamps_are_arranged() {
        let channels = [channel(0, 1.0, 1.0), channel(1, -1.0, -1.0)];
        assert_eq!(channel_positions(&channels, &[], "a"), Some(vec![(1.0, 0.0), (0.0, 1.0)]));

        let lamp = LampPosition { channel_id: 1, name: String::new(), x: 0.25, y: 0.5 };
        let layouts = [AreaLayout { area_id: "a".into(), lamps: vec![lamp] }];
        assert_eq!(channel_positions(&channels, &layouts, "a"), Some(vec![(1.0, 0.0), (0.25, 0.5)]));
        assert_eq!(channel_positions(&channels, &layouts, "b"), Some(vec![(1.0, 0.0), (0.0, 1.0)]));
    }

    #[test]
    fn lamps_in_one_spot_fall_back_to_channel_order() {
        let channels = [channel(0, 0.0, 0.0), channel(1, 0.0, 0.0), channel(2, 0.0, 0.0)];
        let positions = channel_positions(&channels, &[], "a");
        assert!(positions.is_none());
        let spread = [0, 1, 2].map(|index| hue_fraction("spectrum", positions.as_deref(), index, 3));
        assert_eq!(spread, [0.0, 0.5, 1.0]);
    }

    #[test]
    fn moving_a_lamp_changes_its_colour_offset() {
        let before = hue_fraction("spectrum", Some(&[(0.0, 0.5), (1.0, 0.5)]), 0, 2);
        let after = hue_fraction("spectrum", Some(&[(0.8, 0.5), (1.0, 0.5)]), 0, 2);
        assert!((after - before - 0.6).abs() < 1e-6);
        assert_eq!(hue_fraction("alternate", Some(&[(0.2, 0.0), (0.8, 0.0)]), 1, 2), 0.5);
        assert_eq!(hue_fraction("same", Some(&[(0.2, 0.0), (0.8, 0.0)]), 1, 2), 0.0);
    }
}
