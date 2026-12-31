use anyhow::{Context, Result};
use hue_sync::{
    AnalyzerConfig, AudioAnalyzer,
    audio::SystemAudioCapture,
    bridge::{HueBridgeClient, discover},
    config::AppConfig,
};
use std::net::IpAddr;
use std::time::Duration;
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("audio-test") => audio_test(),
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
    println!("  hue-sync --help               Show this help");
}

fn discover_bridges() -> Result<()> {
    println!("Searching the local network for Hue Bridges...");
    let bridges = discover(Duration::from_secs(2))?;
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
    println!("Press the link button on the Hue Bridge, then wait for pairing...");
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
