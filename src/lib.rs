//! Core audio analysis and Hue synchronisation primitives.

pub mod analysis;
pub mod audio;
pub mod bridge;
pub mod color;
pub mod dtls;
pub mod config;
pub mod stream;

pub use analysis::{AnalyzerConfig, AudioAnalyzer, AudioFeatures};
