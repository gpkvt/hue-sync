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
use std::time::Duration;
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("audio-test") => audio_test(),
        Some("sync") => {
            let mut intensity = 1.0_f32;
            let mut brightness = 1.0_f32;
            let mut color_range = 360.0_f32;
            let mut distribution = "spectrum".to_string();
            let mut speed = 0.5_f32;
            while let Some(argument) = args.next() {
                match argument.as_str() {
                    "--intensity" => {
                        intensity = args.next().context("missing value for --intensity")?
                            .parse().context("--intensity must be a number from 0 to 1")?;
                    }
                    "--brightness" => brightness = args.next().context("missing value for --brightness")?.parse().context("invalid brightness")?,
                    "--color-range" => color_range = args.next().context("missing value for --color-range")?.parse().context("invalid color range")?,
                    "--distribution" => distribution = args.next().context("missing value for --distribution")?,
                    "--speed" => speed = args.next().context("missing value for --speed")?.parse().context("invalid reaction speed")?,
                    other => anyhow::bail!("unknown sync option: {other}"),
                }
            }
            anyhow::ensure!((0.0..=1.0).contains(&intensity), "--intensity must be between 0 and 1");
            anyhow::ensure!((0.0..=1.0).contains(&brightness), "--brightness must be between 0 and 1");
            anyhow::ensure!((0.0..=360.0).contains(&color_range), "--color-range must be between 0 and 360");
            anyhow::ensure!(["same", "alternate", "spectrum"].contains(&distribution.as_str()), "distribution must be same, alternate, or spectrum");
            anyhow::ensure!((0.0..=1.0).contains(&speed), "--speed must be between 0 and 1");
            run_sync(intensity, brightness, color_range, &distribution, speed)
        },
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
    println!("  hue-sync sync [--intensity 0..1] [--brightness 0..1] [--color-range 0..360] [--distribution same|alternate|spectrum] [--speed 0..1]  Synchronise the selected Hue area with system audio");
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

fn audio_test() -> Result<()> {
    const FRAME_SIZE: usize = 2048;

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

fn run_sync(intensity: f32, brightness: f32, color_range: f32, distribution: &str, speed: f32) -> Result<()> {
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
    let mut capture = SystemAudioCapture::start()?;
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

    let mut previous_color: Option<Rgb> = None;
    println!("Synchronising audio with Hue area: {}", area.name);
    println!("Press Ctrl+C to stop.");

    while running.load(Ordering::SeqCst) {
        let samples = capture.read_mono_frame(FRAME_SIZE)?;
        let features = analyser.process(&samples)?;
        let target = music_color(features, intensity, brightness);
        let blend = 0.02 + speed * 0.98;
        let color = previous_color.map_or(target, |previous| Rgb {
            red: (previous.red as f32 + (target.red as f32 - previous.red as f32) * blend).round() as u8,
            green: (previous.green as f32 + (target.green as f32 - previous.green as f32) * blend).round() as u8,
            blue: (previous.blue as f32 + (target.blue as f32 - previous.blue as f32) * blend).round() as u8,
        });
        previous_color = Some(color);
        let colors: Vec<ChannelColor> = channels.iter().enumerate().map(|(index, &channel_id)| {
            let fraction = match distribution {
                "alternate" => if index % 2 == 0 { 0.0 } else { 0.5 },
                "spectrum" if channels.len() > 1 => index as f32 / (channels.len() - 1) as f32,
                _ => 0.0,
            };
            ChannelColor { channel_id, color: rotate_hue(color, color_range * fraction) }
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
