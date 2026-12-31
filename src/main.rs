use anyhow::Result;
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    println!("Hue Sync for Linux");
    println!("Audio analysis core initialised.");
    println!("System audio capture and Hue Bridge streaming are not implemented yet.");
    Ok(())
}
