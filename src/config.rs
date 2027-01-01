//! Local configuration storage. Hue credentials are written with owner-only permissions.

use crate::bridge::HueCredentials;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncSettings {
    pub intensity: f32,
    pub brightness: f32,
    pub color_range: f32,
    pub distribution: String,
    pub speed: f32,
    pub audio_source: String,
    pub close_to_tray: bool,
    pub start_hidden: bool,
    pub start_with_sync: bool,
}

impl Default for SyncSettings {
    fn default() -> Self {
        Self {
            intensity: 1.0,
            brightness: 1.0,
            color_range: 360.0,
            distribution: "spectrum".to_string(),
            speed: 0.5,
            audio_source: "system".to_string(),
            close_to_tray: false,
            start_hidden: false,
            start_with_sync: false,
        }
    }
}

impl SyncSettings {
    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!((0.0..=1.0).contains(&self.intensity), "intensity must be between 0 and 1");
        anyhow::ensure!((0.0..=1.0).contains(&self.brightness), "brightness must be between 0 and 1");
        anyhow::ensure!((0.0..=360.0).contains(&self.color_range), "colour range must be between 0 and 360");
        anyhow::ensure!(["same", "alternate", "spectrum"].contains(&self.distribution.as_str()), "invalid colour distribution");
        anyhow::ensure!((0.0..=1.0).contains(&self.speed), "reaction speed must be between 0 and 1");
        anyhow::ensure!(self.audio_source == "system" || self.audio_source.starts_with("app:"), "invalid audio source");
        Ok(())
    }
}


#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AreaLayout {
    pub area_id: String,
    pub lamps: Vec<LampPosition>,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LampPosition {
    pub channel_id: u8,
    pub name: String,
    pub x: f32,
    pub y: f32,
}

impl Default for LampPosition {
    fn default() -> Self { Self { channel_id: 0, name: String::new(), x: 0.5, y: 0.5 } }
}

/// Hue scene to switch to after syncing. The name is kept for display only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalScene {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    #[serde(default)]
    pub hue: Option<HueCredentials>,
    #[serde(default)]
    pub entertainment_area: Option<String>,
    pub normal_scene: Option<NormalScene>,
    pub settings: SyncSettings,
    /// Per-Entertainment-area lamp positions, stored locally without changing Bridge configuration.
    pub area_layouts: Vec<AreaLayout>,
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        let path = config_path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = fs::read_to_string(&path)
            .with_context(|| format!("could not read {}", path.display()))?;
        toml::from_str(&content)
            .with_context(|| format!("could not parse {}", path.display()))
    }

    pub fn save(&self) -> Result<()> {
        let path = config_path()?;
        let directory = path.parent().context("configuration path has no parent")?;
        fs::create_dir_all(directory)
            .with_context(|| format!("could not create {}", directory.display()))?;
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))
            .with_context(|| format!("could not secure {}", directory.display()))?;

        let temporary = path.with_extension("toml.tmp");
        let content = toml::to_string_pretty(self).context("could not serialise configuration")?;
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temporary)
            .with_context(|| format!("could not create {}", temporary.display()))?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600))?;
        fs::rename(&temporary, &path)
            .with_context(|| format!("could not replace {}", path.display()))?;
        Ok(())
    }
}

fn config_path() -> Result<PathBuf> {
    let base = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(path) => PathBuf::from(path),
        None => PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?).join(".config"),
    };
    Ok(base.join("hue-sync").join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_has_no_credentials_or_selected_area() {
        let config = AppConfig::default();
        assert!(config.hue.is_none());
        assert!(config.entertainment_area.is_none());
        assert!(config.normal_scene.is_none());
        assert!(config.area_layouts.is_empty());
    }

    #[test]
    fn normal_scene_survives_saving_and_is_optional() {
        let scene = NormalScene { id: "abc-123".into(), name: "Living room – Bright".into() };
        let config = AppConfig { normal_scene: Some(scene.clone()), ..AppConfig::default() };
        let saved = toml::to_string_pretty(&config).unwrap();
        assert_eq!(toml::from_str::<AppConfig>(&saved).unwrap().normal_scene, Some(scene));
        assert!(toml::from_str::<AppConfig>("[settings]\n").unwrap().normal_scene.is_none());
    }

    #[test]
    fn default_audio_source_is_system_output() {
        assert_eq!(SyncSettings::default().audio_source, "system");
    }

    #[test]
    fn close_to_tray_is_disabled_by_default() {
        assert!(!SyncSettings::default().close_to_tray);
    }

    #[test]
    fn legacy_settings_default_startup_options_to_false() {
        let settings: SyncSettings = toml::from_str("").unwrap();
        assert!(!settings.close_to_tray);
        assert!(!settings.start_hidden);
        assert!(!settings.start_with_sync);
        assert_eq!(settings.audio_source, "system");
    }

    #[test]
    fn audio_source_accepts_system_or_application() {
        let mut settings = SyncSettings::default();
        assert!(settings.validate().is_ok());
        settings.audio_source = "app:firefox".to_string();
        assert!(settings.validate().is_ok());
        settings.audio_source = "microphone".to_string();
        assert!(settings.validate().is_err());
    }
}
