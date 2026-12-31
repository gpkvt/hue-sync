use anyhow::{Context, Result};
use hue_sync::{
    AnalyzerConfig, AudioAnalyzer,
    audio::SystemAudioCapture,
    bridge::{HueBridgeClient, discover},
    color::{music_color, Rgb},
    stream::ChannelColor,
    config::AppConfig,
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
        Some("select-area") => select_area(args.next()),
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
    println!("  hue-sync select-area <id>     Select the Entertainment area to use");
    println!("  hue-sync audio-test           Capture system output and show audio levels");
    println!("  hue-sync audio-apps           List currently active audio applications");
    println!("  hue-sync sync                Synchronise the selected Hue area with system audio (settings are read live)");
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
    const FRAME_SIZE: usize = 2048;

    println!("Capturing the default system output through PipeWire...");
    println!("Press Ctrl+C to stop.");

    let mut capture = SystemAudioCapture::start()?;
    let mut analyser = AudioAnalyzer::new(AnalyzerConfig::default())?;
    let mut frames_until_report = 5_u8;

    loop {
        if last_audio_route_check.elapsed() >= Duration::from_millis(500) {
            if let Err(error) = capture.refresh_application_routing() {
                tracing::warn!("Could not refresh selected application audio routing: {error:#}");
            }
            last_audio_route_check = Instant::now();
        }
        if last_audio_route_check.elapsed() >= Duration::from_millis(500) {
            capture.refresh_application_routing()?;
            last_audio_route_check = Instant::now();
        }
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
    const FRAME_SIZE: usize = 2048;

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

    let running = Arc::new(AtomicBool::new(true));
    let signal_running = Arc::clone(&running);
    ctrlc::set_handler(move || signal_running.store(false, Ordering::SeqCst))
        .context("could not install Ctrl+C handler")?;

    let mut settings = AppConfig::load()?.settings;
    settings.validate()?;
    let mut active_audio_source = settings.audio_source.clone();
    let mut last_settings_check = Instant::now();
    let mut last_audio_route_check = Instant::now();
    let mut previous_color: Option<Rgb> = None;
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
                }
            }
            last_settings_check = Instant::now();
        }
        let samples = capture.read_mono_frame(FRAME_SIZE)?;
        let features = analyser.process(&samples)?;
        let target = music_color(features, settings.intensity, settings.brightness);
        let blend = 0.02 + settings.speed * 0.98;
        let color = previous_color.map_or(target, |previous| Rgb {
            red: (previous.red as f32 + (target.red as f32 - previous.red as f32) * blend).round() as u8,
            green: (previous.green as f32 + (target.green as f32 - previous.green as f32) * blend).round() as u8,
            blue: (previous.blue as f32 + (target.blue as f32 - previous.blue as f32) * blend).round() as u8,
        });
        previous_color = Some(color);
        let colors: Vec<ChannelColor> = channels.iter().enumerate().map(|(index, &channel_id)| {
            let fraction = match settings.distribution.as_str() {
                "alternate" => if index % 2 == 0 { 0.0 } else { 0.5 },
                "spectrum" if channels.len() > 1 => index as f32 / (channels.len() - 1) as f32,
                _ => 0.0,
            };
            ChannelColor { channel_id, color: rotate_hue(color, settings.color_range * fraction) }
        }).collect();
        streamer.send_colors(&colors)?;
    }

    println!("Stopping Hue Entertainment stream...");
    Ok(())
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
