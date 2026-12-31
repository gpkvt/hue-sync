//! Core audio analysis and Hue synchronisation primitives.

pub mod analysis;
pub mod audio;
pub mod color;

pub use analysis::{AnalyzerConfig, AudioAnalyzer, AudioFeatures};
