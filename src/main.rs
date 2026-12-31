use anyhow::Result;
use hue_sync::{AnalyzerConfig, AudioAnalyzer, audio::SystemAudioCapture};
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    match std::env::args().nth(1).as_deref() {
        Some("audio-test") => audio_test(),
        Some("--help" | "-h") | None => {
            println!("Hue Sync for Linux");
            println!();
            println!("Usage:");
            println!("  hue-sync audio-test   Capture system output and show audio levels");
            println!("  hue-sync --help       Show this help");
            Ok(())
        }
        Some(command) => anyhow::bail!("unknown command: {command}"),
    }
}

fn audio_test() -> Result<()> {
    const FRAME_SIZE: usize = 2048;

    println!("Capturing the default system output through PipeWire...");
    println!("Press Ctrl+C to stop.");

    let mut capture = SystemAudioCapture::start()?;
    let mut analyser = AudioAnalyzer::new(AnalyzerConfig::default())?;
    let mut frame_count = 0_u32;

    loop {
        let samples = capture.read_mono_frame(FRAME_SIZE)?;
        let features = analyser.process(&samples)?;
        frame_count += 1;

        if frame_count % 5 == 0 {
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
