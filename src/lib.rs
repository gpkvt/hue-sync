//! Core audio analysis and Hue synchronisation primitives.

pub mod analysis;
pub mod audio;
pub mod bridge;
pub mod color;
pub mod config;

pub use analysis::{AnalyzerConfig, AudioAnalyzer, AudioFeatures};
